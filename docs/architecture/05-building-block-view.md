# Building block view

The workspace is hexagonal. `meta-whatsapp-core` owns the error tree, the
ids and the ports, and does no I/O. Adapters implement the ports.

```mermaid
flowchart TB
  facade["meta-whatsapp-rs (facade, inbox)"] --> client["meta-whatsapp-client"]
  facade --> webhooks["meta-whatsapp-webhooks"]
  facade --> adapters["meta-whatsapp-adapters"]
  facade --> bot["meta-whatsapp-bot"]
  facade --> typst["meta-whatsapp-typst"]
  bot --> client
  bot --> webhooks
  client --> core["meta-whatsapp-core (ports)"]
  webhooks --> core
  adapters --> core
  server["meta-whatsapp-server and its crates"] --> facade
```

## The library

| Block | What it does | Detail |
| --- | --- | --- |
| `meta-whatsapp-core` | Error tree, ids, config and the ports. No I/O, no runtime. | [Ports](../architecture.md#ports-meta-whatsapp-core), [error tree](../error-tree.md) |
| `meta-whatsapp-client` | The Graph API client, one module per endpoint family. | [Client](../client.md), [feature modules](../feature-modules.md), [Embedded Signup](../embedded-signup-module.md) |
| `meta-whatsapp-webhooks` | Verify, parse, normalize, deduplicate and dispatch. | [Webhooks crate](../webhooks-crate.md) |
| `meta-whatsapp-adapters` | The ports' implementations: reqwest, the stores, the sinks. | [Adapters](../adapters.md) |
| `meta-whatsapp-typst` | Typst to PDF or PNG for documents and images. | [Typst](../architecture.md#typst-meta-whatsapp-typst) |
| `meta-whatsapp-bot` | A bot framework over webhooks. | [Bot framework](../bot-framework.md) |
| `meta-whatsapp-rs` | The facade: re-exports, prelude, the CMS inbox, the examples. | [CMS inbox](../inbox.md) |

## The service

`meta-whatsapp-server` is a binary. Its Cargo features compose the
service's crates: a core (`meta-whatsapp-server-core`), an HTTP layer,
the `/v1` routes, and a memory or a Postgres backend. See
[the service](../service.md) and [design/server.md](../design/server.md).

## The dependency rule

Every library crate depends on core. No library crate depends on the
facade or on a service crate. The client and the webhooks never depend on
each other or on the adapters. An adapter never leaks its library's types
through a port.

Sources: [architecture.md § Layout](../architecture.md#layout),
[claude-code.agent.md § Architecture in one screen](../claude-code.agent.md#architecture-in-one-screen).
