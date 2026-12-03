# Context and scope

The toolkit sits between an integrator's application and Meta. This page
lists what crosses each boundary.

```mermaid
flowchart LR
  rust["Integrator's Rust app"] -->|depends on| lib["meta-whatsapp-rs (library)"]
  app["App not written in Rust"] -->|HTTP /v1| srv["meta-whatsapp-server"]
  srv -->|depends on| lib
  lib -->|Graph API over HTTPS| graph["Meta Graph API"]
  meta["Meta webhooks"] -->|POST, X-Hub-Signature-256| lib
  web["Merchant's browser (Facebook JS SDK)"] -->|Embedded Signup code| rust
  lib -->|stores| db[("Postgres, SQLite, Redis, MongoDB")]
```

| Neighbour | What crosses the boundary |
| --- | --- |
| Integrator's Rust app | Calls the client, the webhooks, the inbox and the bot through the `meta-whatsapp-rs` facade. |
| App not written in Rust | Calls the service's `/v1` HTTP API with an API key. |
| Meta Graph API | Every outbound request, through `GraphRequest` and the `HttpTransport` port. |
| Meta webhooks | Signed POST bodies. The webhooks crate verifies, parses, deduplicates and delivers them to an `EventSink`. |
| Merchant's browser | Embedded Signup: the Facebook JS SDK returns a code that the backend redeems. |
| Stores | Key/value and conversation records, behind the `KvStore` and `ConversationStore` ports. |

Sources: [architecture.md § Layout](../architecture.md#layout),
[architecture.md § Ports](../architecture.md#ports-meta-whatsapp-core),
[claude-code.agent.md § Architecture in one screen](../claude-code.agent.md#architecture-in-one-screen),
[embedded-signup-module.md](../embedded-signup-module.md),
[guides/server.md](../guides/server.md).
