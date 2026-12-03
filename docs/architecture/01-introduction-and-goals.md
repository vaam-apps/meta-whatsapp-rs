# Introduction and goals

meta-whatsapp-rs is a Rust toolkit for Meta's WhatsApp Business Platform.
It holds a typed client for Meta's Cloud API, webhooks, storage, transport
and sink adapters, and Typst documents. It also ships
`meta-whatsapp-server`, an HTTP service for apps not written in Rust.

## The three products

The toolkit serves three products:

1. **E-commerce marketing**: templates, the Marketing Messages API, In-App
   Signup opt-ins, catalogs and product messages.
2. **In-app chat in a CMS**: each merchant onboards their own number with
   Embedded Signup. Their customers' messages arrive by webhook, are stored
   per conversation and stream live to the merchant's inbox.
3. **Authentication**: one-time codes over authentication templates.

## Quality goals

| Goal | What it means here |
| --- | --- |
| Meta can add fields | A new Meta field never breaks parsing: no `deny_unknown_fields` on responses or webhooks, and an extensible enum has a catch-all. |
| Secrets stay secret | Tokens, app secrets, codes and PINs never reach `Debug`, logs, error messages or logged URLs. |
| Stored data survives upgrades | The stable identifiers never change, because data is encrypted into, hashed into or named by them. |

## Stakeholders

- Integrators who build the e-commerce backend or the CMS in Rust.
- Teams whose app is not written in Rust, through the service.
- The owner and the coordinating agent, who decide under the rule in
  [AGENTS.md](../../AGENTS.md#decisions).

Sources: [architecture.md § Goals](../architecture.md#goals),
[README.md](../../README.md),
[contributing.agent.md § Conventions](../contributing.agent.md#conventions),
[stable-identifiers.md](../stable-identifiers.md#stable-identifiers).
