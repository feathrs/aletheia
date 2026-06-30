# Aletheia

Moderation sidecar for chat bots (e.g. KumaBot). Aletheia consumes a platform-agnostic event stream, combines content assessment with user trust and behavior analysis, and returns semantic verdicts for the consumer to enforce.

## Architecture

```
KumaBot (Node) ──gRPC stream──► aletheia-server
                                      │
                                      ├─ embeds aletheia-core (engine)
                                      └─ glues concrete stores (memory, …)
```

## Crates

| Crate | Role |
|---|---|
| `aletheia-core` | Domain types, traits (`ContentAssessor`, `TrustStore`, …), orchestration |
| `aletheia-server` | Proto, gRPC transport, sidecar binary, runtime glue |

Concrete persistence backends (in-memory today; SQLite later) live in the server crate and implement core traits. A durable backend can later be extracted to its own crate and wired in alongside core.

## Running

```bash
cargo run -p aletheia-server
cargo run -p aletheia-server -- --uds /tmp/aletheia.sock
```

## Node client

See `packages/aletheia-client` for the companion library that wraps gRPC and provides scoped ID helpers for Twitch/Discord.

## Event model

Events are submitted by the consumer with consumer-defined scoped IDs:

- **Presence** — join/leave/part
- **Content** — messages, commands, edits
- **NonContent** — follows, reactions, raids, etc.

Each event may include a disposition with visibility hints and per-event rule overrides. Verdict actions are semantic; the bot maps them to platform-specific enforcement.
