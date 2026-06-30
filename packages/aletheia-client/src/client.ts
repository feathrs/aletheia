import path from 'node:path';
import { fileURLToPath } from 'node:url';
import * as grpc from '@grpc/grpc-js';
import * as protoLoader from '@grpc/proto-loader';
import type {
  AletheiaClientOptions,
  ContentEvent,
  EventDisposition,
  ModerationEvent,
  NonContentEvent,
  PresenceEvent,
  UserRef,
  Verdict,
  Visibility,
} from './types.js';

const PKG_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const DEFAULT_PROTO = path.join(PKG_ROOT, 'proto/aletheia/v1/moderation.proto');

const VISIBILITY_TO_PROTO: Record<Visibility, number> = {
  unspecified: 0,
  public: 1,
  moderators: 2,
  private: 3,
  internal: 4,
};

const VISIBILITY_FROM_PROTO = [
  'unspecified',
  'public',
  'moderators',
  'private',
  'internal',
] as const;

const VERDICT_FROM_PROTO = [
  'unspecified',
  'allow',
  'flag',
  'restrict',
  'remove',
  'sanction',
] as const;

type ModerationClient = grpc.Client & {
  moderate: () => grpc.ClientDuplexStream<unknown, unknown>;
  health: (
    req: Record<string, never>,
    cb: (err: grpc.ServiceError | null, res: { ready: boolean; version: string }) => void,
  ) => void;
};

function loadClient(protoPath: string, address: string): ModerationClient {
  const packageDefinition = protoLoader.loadSync(protoPath, {
    keepCase: false,
    longs: String,
    enums: String,
    defaults: true,
    oneofs: true,
    includeDirs: [path.dirname(path.dirname(path.dirname(protoPath)))],
  });
  const proto = grpc.loadPackageDefinition(packageDefinition) as unknown as {
    aletheia: { v1: { ModerationService: new (addr: string, creds: grpc.ChannelCredentials) => ModerationClient } };
  };
  return new proto.aletheia.v1.ModerationService(address, grpc.credentials.createInsecure());
}

function scopedIdToProto(id: { scope: string; namespace: string; id: string }) {
  return { scope: id.scope, namespace: id.namespace, id: id.id };
}

function userRefToProto(user: UserRef) {
  return {
    identity: scopedIdToProto(user.identity),
    attributes: user.attributes ?? {},
  };
}

function dispositionToProto(disposition?: EventDisposition) {
  if (!disposition) return undefined;
  return {
    visibility: VISIBILITY_TO_PROTO[disposition.visibility ?? 'unspecified'],
    rules: {
      disabledRules: disposition.rules?.disabledRules ?? [],
      enabledRules: disposition.rules?.enabledRules ?? [],
    },
  };
}

function presenceKindToProto(kind: PresenceEvent['kind']): string {
  return kind.toUpperCase();
}

function contentKindToProto(kind: ContentEvent['kind']): string {
  return kind.toUpperCase();
}

function nonContentKindToProto(kind: NonContentEvent['kind']): string {
  if (kind === 'channel_points') return 'CHANNEL_POINTS';
  return kind.toUpperCase();
}

export function eventToProto(event: ModerationEvent): Record<string, unknown> {
  const base = {
    eventId: event.eventId,
    observedAtMs: event.observedAtMs,
    context: scopedIdToProto(event.context),
    disposition: dispositionToProto(event.disposition),
  };

  switch (event.kind.type) {
    case 'presence':
      return {
        ...base,
        presence: {
          user: userRefToProto(event.kind.event.user),
          kind: presenceKindToProto(event.kind.event.kind),
        },
      };
    case 'content':
      return {
        ...base,
        content: {
          author: userRefToProto(event.kind.event.author),
          body: event.kind.event.body,
          kind: contentKindToProto(event.kind.event.kind),
          metadata: event.kind.event.metadata ?? {},
        },
      };
    case 'non_content':
      return {
        ...base,
        nonContent: {
          actor: userRefToProto(event.kind.event.actor),
          kind: nonContentKindToProto(event.kind.event.kind),
          metadata: event.kind.event.metadata ?? {},
        },
      };
  }
}

function verdictFromProto(raw: Record<string, unknown>): Verdict {
  const scores = (raw.scores ?? {}) as Record<string, unknown>;
  const hints = (raw.hints ?? {}) as Record<string, unknown>;
  const actionIndex = Number(raw.action ?? 0);
  return {
    eventId: String(raw.eventId ?? ''),
    action: VERDICT_FROM_PROTO[actionIndex] ?? 'unspecified',
    combinedScore: Number(raw.combinedScore ?? 0),
    scores: {
      contentRisk: Number(scores.contentRisk ?? 0),
      trustRisk: Number(scores.trustRisk ?? 0),
      behaviorRisk: Number(scores.behaviorRisk ?? 0),
      signals: (scores.signals as string[]) ?? [],
    },
    reasons: (raw.reasons as string[]) ?? [],
    hints: {
      timeoutSecs: hints.timeoutSecs as number | undefined,
      message: hints.message as string | undefined,
      platformActions: (hints.platformActions as Record<string, string>) ?? {},
    },
  };
}

/**
 * Streaming gRPC client for the Aletheia moderation sidecar.
 */
export class AletheiaClient {
  private readonly client: ModerationClient;
  private readonly deadlineMs: number;
  private stream: grpc.ClientDuplexStream<unknown, unknown> | null = null;
  private readonly pending = new Map<
    string,
    { resolve: (v: Verdict) => void; reject: (e: Error) => void; timer: NodeJS.Timeout }
  >();

  constructor(options: AletheiaClientOptions = {}) {
    const address = options.address ?? '127.0.0.1:50051';
    const protoPath = options.protoPath ?? DEFAULT_PROTO;
    this.deadlineMs = options.deadlineMs ?? 50;
    this.client = loadClient(protoPath, address);
  }

  connect(sessionId = 'default'): void {
    if (this.stream) return;
    this.stream = this.client.moderate();
    this.stream.on('data', (response: Record<string, unknown>) => {
      const payload = response.payload as Record<string, unknown> | undefined;
      if (!payload) return;
      if ('verdict' in payload && payload.verdict) {
        const verdict = verdictFromProto(payload.verdict as Record<string, unknown>);
        const pending = this.pending.get(verdict.eventId);
        if (pending) {
          clearTimeout(pending.timer);
          this.pending.delete(verdict.eventId);
          pending.resolve(verdict);
        }
      }
    });
    this.stream.on('error', (err) => {
      for (const [, pending] of this.pending) {
        pending.reject(err);
        clearTimeout(pending.timer);
      }
      this.pending.clear();
      this.stream = null;
    });
    this.configureSession(sessionId);
  }

  close(): void {
    this.stream?.end();
    this.stream = null;
  }

  configureSession(sessionId: string, metadata: Record<string, string> = {}): void {
    this.ensureStream().write({
      configure: { sessionId, metadata },
    });
  }

  async moderate(event: ModerationEvent): Promise<Verdict> {
    this.connect();
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(event.eventId);
        reject(new Error(`aletheia deadline exceeded for ${event.eventId}`));
      }, this.deadlineMs);
      this.pending.set(event.eventId, { resolve, reject, timer });
      this.ensureStream().write({
        submit: { event: eventToProto(event) },
      });
    });
  }

  async health(): Promise<{ ready: boolean; version: string }> {
    return new Promise((resolve, reject) => {
      this.client.health({}, (err, res) => {
        if (err) reject(err);
        else resolve(res);
      });
    });
  }

  private ensureStream(): grpc.ClientDuplexStream<unknown, unknown> {
    if (!this.stream) {
      this.connect();
    }
    return this.stream!;
  }
}

export { VISIBILITY_FROM_PROTO };
