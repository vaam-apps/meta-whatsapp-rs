# Working on meta-whatsapp-rs: detail for agents

For people: [CONTRIBUTING.md](../CONTRIBUTING.md). This page holds the working detail that [AGENTS.md](../AGENTS.md) points to.

## The repository and its documents

Rust toolkit for Meta's WhatsApp Business Platform: typed Graph API client,
webhooks, storage/transport/sink adapters, Typst documents. Built for three
products — e-commerce marketing, in-app merchant↔customer chat in a CMS,
and WhatsApp OTP authentication.

**Read [`docs/architecture.md`](architecture.md) before designing
anything.** It is the spec. [`docs/coverage.md`](coverage.md) says what
exists and what does not; [`docs/parity.md`](parity.md) compares it
with Zaileys and Meta's Cloud API, capability by capability, and
[`docs/categories.md`](categories.md) by Meta platform category;
[`docs/roadmap.md`](roadmap.md) is the plan to parity, in PR-sized
items. [`OPEN_QUESTIONS.md`](../OPEN_QUESTIONS.md) lists the decisions the code
has not made, and how each was decided (§ Decisions below).
[`CONTRIBUTING.md`](../CONTRIBUTING.md) and
[`docs/dev-environment.md`](dev-environment.md) cover setup and process.

## Decisions

Since 2026-09-26 the owner delegates this repository's decisions, on one
condition: every choice stays swappable. The rule:

- **Who decides**: the coordinating agent. An implementer's draft
  proposes a choice, in its report and its PR body; it does not record
  one.
- **What it covers**: the entries of `OPEN_QUESTIONS.md`, the design's
  D-rows ([design §10](https://github.com/vaam-apps/meta-whatsapp-rs/blob/74a41ab/docs/design/server.md#10-decisions)), and any
  decision a task meets on the way.
- **The test**: a choice may be decided when it ships swappable (behind
  a trait, a port or a setting, with a documented way to swap it), or
  names the [roadmap](roadmap.md) item that adds the swap.
- **What stays the owner's**, even when the choice would ship
  swappable: legal and terms-of-service choices, licences among them;
  what cannot be undone: irreversible deletion or data migrations, a
  released contract, and the stable identifiers
  (`docs/architecture.md` § Stable identifiers). When unsure whether a
  choice is one of these, it is the owner's: surface it, never pick a
  default. The ones that wait for the owner before parity are
  [roadmap.md § Owner touchpoints](roadmap.md#owner-touchpoints).
- **Legal acts**: the code decides nothing legal. Where Meta ties a
  legal act to an API call (accepting terms, signing an agreement), the
  library exposes it as an explicit call that no other call makes, and
  the service as an explicit, audited operator action, off until the
  deployment enables it and never taken automatically. Performing it is
  the deployer's decision, for their own deployment.
- **Recording**: in the entry, in the format the
  [`OPEN_QUESTIONS.md`](../OPEN_QUESTIONS.md) header gives, and for the
  service in design §10.
- For this repository only, and only while the choice stays swappable,
  this replaces the global rule to surface a decision reserved for the
  maintainer rather than pick a default.

## Commands

| Command | What it proves |
| --- | --- |
| `just ci` | **The gate.** CI runs `just ci`'s recipes across parallel jobs (a test pins that it runs every one of them), and a final job named `just ci` fails unless they all pass. Nothing is "verified" until it exits 0 on the final head. |
| `just lint` | `cargo fmt --check` + clippy (pedantic, `-D warnings`) |
| `just test` | unit + in-process tests; `live_*` tests *skip* here |
| `just test-live` | adapter, facade (the inbox's `live_postgres_*` tests), bot (retention's `live_postgres_*` tests) and service (`meta-whatsapp-server`, the Postgres backend's `meta-whatsapp-server-store-postgres` and the MongoDB outbox spike's `meta-whatsapp-server-store-mongodb`) tests against real Postgres, Redis and MongoDB (a single-node replica set), with `META_WHATSAPP_RS_REQUIRE_LIVE=1` so a missing service **fails** |
| `just test-live-clean` | drops the `wa_test_*` databases and `wa_test_*` / `wa_server_test_*` schemas live runs left on the test Postgres, their `wa-test:*` keys on the test Redis and the TLS Redis, and the `wa_test_*` databases on the test MongoDB (killed runs; a panicking live test deletes its own); not during a live run |
| `just doc` | rustdoc with `-D warnings` (broken intra-doc links fail) |
| `just features` | each adapter feature compiled alone |
| `just skills-check` | every consumer skill's `Verified against meta-whatsapp-rs <sha>` stamp is a commit in HEAD's history, directly or listed as `Squashed-commit:` by a squash commit on main (the rest of the skill checks run in `just test`: `crates/meta-whatsapp-rs/tests/skills.rs`) |
| `just skills-ts` | the server skills' TypeScript examples type-check against types generated from `crates/meta-whatsapp-server/openapi/v1.json` (Node pinned in `tools/skills-ts/.nvmrc`; part of `just ci`) |
| `just squash-body <pr>` | the body of a PR's squash commit: its commits as `Squashed-commit:` lines plus their co-authors (CONTRIBUTING.md § Merging) |
| `just docs-mcp` | serve this repository's docs and consumer skills over MCP's stdio transport (`tools/docs-mcp`: `list`, `search`, `read` by page or section; read-only, never `.meta-docs/`); registering it with an MCP client is `docs/dev-environment.md` § The docs MCP server |
| `just meta-docs` | mirror Meta's docs as Markdown into `.meta-docs/` (gitignored): one request every 15 s (`--delay-secs`), backing off on HTTP 429, over an hour and a half; `--missing-only` retries just the pages its `README.md` lists as unavailable |

Toolchain is pinned in `rust-toolchain.toml` (1.98.1, edition 2024); `just
ci` also needs Node, the major version of `tools/skills-ts/.nvmrc` (24),
and npm's registry, for `just skills-ts`. Run
`just ci`, not a reconstruction of it: the flags you drop are the ones that
were set on purpose.

## Meta's docs are the source of truth

Meta serves every doc page as Markdown: append `.md` to the URL, e.g.
`https://developers.facebook.com/documentation/business-messaging/whatsapp/webhooks/reference/messages/text.md`.
`just meta-docs` mirrors all of them into `.meta-docs/` with the same paths,
slowly on purpose (Meta rate-limits a fast crawl); `.meta-docs/README.md`
lists the pages still missing, and `just meta-docs --missing-only` retries
them. Before writing or reviewing an endpoint, **read its page there** and copy
request/response examples into tests. Never guess a field name. Never
commit `.meta-docs/` — the docs are Meta's copyrighted material; write our
own notes in our own words instead.

Graph API version: `ApiVersion::DEFAULT` = v25.0 (what the docs use as of
2026-09-24). Business-scoped user IDs (BSUID) are mandatory from 2026: every
webhook carries `user_id`, and `wa_id` may be absent — never key a user by
phone number alone.

## Conventions

- **Errors**: `meta_whatsapp_core::Error` tree, `thiserror` for typed nodes, `anyhow`
  only as the opaque leaf for code we don't own. Branch on `ErrorKind`,
  never on messages. Multi-step flows use `Error::in_step`.
- **Requests** only through `GraphRequest` (auth, retries, error decoding,
  credential host allowlist live there). Endpoint modules never touch the
  transport.
- **Serde**: never `deny_unknown_fields` on responses/webhooks; extensible
  enums get an `Unknown`/`Other` catch-all. A new Meta field must never
  break parsing.
- **Secrets** (`AccessToken`, `AppSecret`, OTP codes, PINs) never reach
  `Debug`, logs, error messages, or URLs we log. `GraphRequest`'s `Debug`
  omits the query for this reason.
- **SQL lives in `.sql` files**, never in Rust strings: one statement per
  file under `crates/<crate>/sql/<area>/<operation>.sql`, embedded with
  `include_str!` and, in the library adapters, rendered for the store's
  `TablePrefix` once at construction (`TablePrefix::render`, the same
  `{prefix}` placeholder the migrations use). A statement has one fixed
  shape: a variable list is bound as an array (`= ANY($1)`, `unnest`; on
  SQLite `json_each`), never spliced. A Postgres transaction of several
  round trips becomes one function when it keeps its locks, answers and
  errors exactly; the function is created by a new migration and named
  with a version (`{prefix}<area>_<op>_v1`, `wa_server_<area>_<op>_v1`),
  a stable identifier: a change is a `_v2` beside it, never `CREATE OR
  REPLACE` of what a previous release calls. Tests may keep inline SQL.
- **No unwrap/expect/panic in library code** (clippy denies them via
  `-D warnings`); tests may.
- **Tests** use `meta_whatsapp_core::testing::ScriptedTransport`; assert method, path,
  query, auth and exact JSON; assert `remaining() == 0`.
- **Lints**: `unsafe_code = forbid`, `missing_docs`, clippy pedantic.
- **Commits**: Conventional Commits (`feat(webhooks): …`). PRs are
  squash-merged: cite "PR #N", not the branch's own commits, and use
  `just squash-body <pr>` as the squash body (CONTRIBUTING.md § Merging).

## Verification discipline

- A skipped test is not a passing test. `live_*` tests skip without a
  service URL; only `just test-live` (which sets `META_WHATSAPP_RS_REQUIRE_LIVE=1`)
  proves them.
- When local disagrees with CI, CI is the evidence.
- A sub-agent's "all green" is a claim. Check the branch resolves, the files
  exist, and `just ci` exits 0 yourself.
- Name the decisive test when reviewing: delete the guard and confirm a test
  fails.

## Companion docs and skills

- Developer skills (working **on** meta-whatsapp-rs): `.claude/skills/`.
- Consumer skills (working **with** meta-whatsapp-rs, e.g. in the e-commerce or CMS
  repo): `skills/<name>/`, one task each, installable with
  `npx skills add vaam-apps/meta-whatsapp-rs`. Each carries a
  `Verified against meta-whatsapp-rs <full sha> (<date>)` stamp; its Rust blocks are
  excerpts of its `examples/*.rs`, which `just test` compiles and runs
  (`crates/meta-whatsapp-rs/tests/skills.rs`; CONTRIBUTING.md § "How the consumer
  skills are kept true"). The service's skills (`meta-whatsapp-rs-server*`)
  speak HTTP instead: their `ts` blocks are excerpts of `examples/*.ts`,
  which `just skills-ts` type-checks against the committed OpenAPI
  document, and their routes, schemas, codes and variables are checked
  against it and the service's source. Developer skills are `internal`:
  the installer never offers them.
- A change to a public API is not done until `docs/`, `skills/` and the
  rustdoc agree with it. Say in the PR what happened to each (a link, or
  `n/a — <reason>`).
- A change to a capability updates its docs in the same PR. These are
  its rows in `docs/parity.md` and `docs/coverage.md`, its category in
  `docs/categories.md`, and its item in `docs/data/roadmap.toml` and
  `docs/roadmap.md`. A row says done only when the code shows it. `crates/meta-whatsapp-rs/tests/docs_tables.rs`
  (in `just test`) checks the tables' counts, statuses, cross-references
  and cited symbols.
