import type { ScopedId } from './scoped-id.js';

export type Visibility =
  | 'unspecified'
  | 'public'
  | 'moderators'
  | 'private'
  | 'internal';

export interface RuleOverrides {
  disabledRules?: string[];
  enabledRules?: string[];
}

export interface EventDisposition {
  visibility?: Visibility;
  rules?: RuleOverrides;
}

export interface UserRef {
  identity: ScopedId;
  attributes?: Record<string, string>;
}

export type PresenceKind = 'unspecified' | 'join' | 'leave' | 'part';
export type ContentKind = 'unspecified' | 'message' | 'command' | 'edit';
export type NonContentKind =
  | 'unspecified'
  | 'follow'
  | 'subscribe'
  | 'reaction'
  | 'raid'
  | 'channel_points';

export interface PresenceEvent {
  user: UserRef;
  kind: PresenceKind;
}

export interface ContentEvent {
  author: UserRef;
  body: string;
  kind: ContentKind;
  metadata?: Record<string, string>;
}

export interface NonContentEvent {
  actor: UserRef;
  kind: NonContentKind;
  metadata?: Record<string, string>;
}

export type EventKind =
  | { type: 'presence'; event: PresenceEvent }
  | { type: 'content'; event: ContentEvent }
  | { type: 'non_content'; event: NonContentEvent };

export interface ModerationEvent {
  eventId: string;
  observedAtMs: number;
  context: ScopedId;
  disposition?: EventDisposition;
  kind: EventKind;
}

export type VerdictAction =
  | 'unspecified'
  | 'allow'
  | 'flag'
  | 'restrict'
  | 'remove'
  | 'sanction';

export interface AssessmentScores {
  contentRisk: number;
  trustRisk: number;
  behaviorRisk: number;
  signals: string[];
}

export interface VerdictHints {
  timeoutSecs?: number;
  message?: string;
  platformActions?: Record<string, string>;
}

export interface Verdict {
  eventId: string;
  action: VerdictAction;
  combinedScore: number;
  scores: AssessmentScores;
  reasons: string[];
  hints: VerdictHints;
}

export interface AletheiaClientOptions {
  address?: string;
  protoPath?: string;
  deadlineMs?: number;
}
