# meta-whatsapp-rs — agent guide

Rust toolkit for Meta's WhatsApp Business Platform: typed Graph API client,
webhooks, storage/transport/sink adapters, Typst documents. Built for three
products — e-commerce marketing, in-app merchant↔customer chat in a CMS,
and WhatsApp OTP authentication.

## Read first

- [docs/architecture.md](docs/architecture.md) is the spec. Read it before you design anything.
- [docs/contributing.agent.md](docs/contributing.agent.md): the commands, the conventions, verification, and the docs and skills rules.
- [docs/claude-code.agent.md](docs/claude-code.agent.md): one test at a time, the architecture in one screen, and the gotchas.
- The plan and the status: [roadmap](docs/roadmap.md), [parity](docs/parity.md), [categories](docs/categories.md), [coverage](docs/coverage.md) and [OPEN_QUESTIONS.md](OPEN_QUESTIONS.md).

## Decisions

The owner delegates this repository's decisions to the coordinating agent, on one condition: every choice stays swappable.

- A choice ships swappable (a trait, a port or a setting), or it names the roadmap item that adds the swap.
- The owner keeps legal and terms-of-service choices, licences, what cannot be undone and the stable identifiers. When unsure, surface the choice.
- The code decides nothing legal. A legal act is an explicit call, off until the deployment enables it.
- The full rule: [contributing.agent.md § Decisions](docs/contributing.agent.md#decisions).

## Rules

- `just ci` is the gate. Nothing is verified until it exits 0 on the final head. Run it, not a reconstruction of it.
- Meta's docs are the source of truth. Read the endpoint's page (`just meta-docs`) first. Never guess a field name, and never commit `.meta-docs/`.
- Key a user by business-scoped user id (`user_id`), never by phone number alone.
- Branch on `ErrorKind`, never on messages. Send requests only through `GraphRequest`.
- No `deny_unknown_fields` on responses or webhooks.
- Secrets never reach `Debug`, logs, error messages or logged URLs.
- A public API change updates `docs/`, `skills/` and the rustdoc in the same PR. A capability change updates its rows in the parity, categories, coverage and roadmap pages.
- Conventional Commits. PRs are squash-merged with `just squash-body <pr>`.
