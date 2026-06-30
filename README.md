# Aletheia

Moderation sidecar for chat bots (e.g. KumaBot). Aletheia consumes a platform-agnostic event stream, combines content assessment with user trust and behavior analysis, and returns semantic verdicts for the consumer to enforce.

## Architecture

```
KumaBot (Node) ──gRPC stream──► aletheia-server (Rust)
                                      │
                    ┌─────────────────┼─────────────────┐
                    ▼                 ▼                 ▼
              ContentAssessor   TrustEvaluator   BehaviorAnalyzer
                    │                 │                 │
                    └────────────┬────┴────────┬────────┘
                                 ▼             ▼
                          ModerationEngine   StoreBundle
                                 │
                                 ▼
                            Verdict stream
```

## Crates

| Crate | Role |
|---|---|
| `aletheia-types` | Platform-agnostic events, scores, verdicts |
| `aletheia-proto` | Protobuf + gRPC codegen |
| `aletheia-assess` | Content assessment trait |
| `aletheia-trust` | Trust + behavior analysis traits |
| `aletheia-store` | Trust and correlation persistence traits |
| `aletheia-core` | Orchestration and verdict resolution |
| `aletheia-transport` | gRPC transport (Tonic) |
| `aletheia-server` | Runnable sidecar binary |

## Running

```bash
cargo run -p aletheia-server
# or via unix socket:
cargo run -p aletheia-server -- --uds /tmp/aletheia.sock
```

## Node client

See `packages/aletheia-client` for the companion library that wraps gRPC and provides scoped ID helpers for Twitch/Discord.

## Event model

Events are submitted by the consumer with consumer-defined [`ScopedId`](crates/aletheia-types/src/lib.rs) values:

- **Presence** — join/leave/part
- **Content** — messages, commands, edits
- **NonContent** — follows, reactions, raids, etc.

Each event may include an [`EventDisposition`](crates/aletheia-types/src/lib.rs) with visibility hints and per-event rule overrides.

Verdict actions (`Allow`, `Flag`, `Restrict`, `Remove`, `Sanction`) are semantic; the bot maps them to platform-specific enforcement.
