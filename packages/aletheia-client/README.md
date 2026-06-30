# @feathrs/aletheia-client

Node companion library for the [Aletheia](https://github.com/feathrs/aletheia) moderation sidecar.

## Install

```bash
pnpm add @feathrs/aletheia-client
```

## Usage

```typescript
import {
  AletheiaClient,
  twitch,
  type ModerationEvent,
} from '@feathrs/aletheia-client';

const client = new AletheiaClient({ address: '127.0.0.1:50051', deadlineMs: 50 });
client.connect('kumabot-prod');

const channelId = '12345';
const event: ModerationEvent = {
  eventId: crypto.randomUUID(),
  observedAtMs: Date.now(),
  context: twitch.twitchChatContext(channelId),
  kind: {
    type: 'content',
    event: {
      author: twitch.twitchUserRef({
        channelId,
        userId: '999',
        login: 'newviewer',
      }, { account_age_days: '0' }),
      body: 'hello world',
      kind: 'message',
    },
  },
};

const verdict = await client.moderate(event);
// Map verdict.action to Twitch enforcement in KumaBot
```

## Scoped IDs

Platform-specific layout lives under `twitch` and `discord` helpers. Aletheia treats all identities as opaque `scope:namespace:id` triples — the consumer decides what each segment means.

```typescript
import { scopedId, canonical, SCOPES, Namespaces } from '@feathrs/aletheia-client';

const id = scopedId(SCOPES.TWITCH, Namespaces.twitch.user('123'), '123');
canonical(id); // "twitch:user:123:123"
```

## gRPC

The client uses bidirectional streaming (`Moderate` RPC). Each submitted event is correlated by `eventId`; verdicts arrive on the same stream.

Default proto path: `proto/aletheia/v1/moderation.proto` (bundled with this package).
