# Contributing to meta-whatsapp-rs

Read [AGENTS.md](AGENTS.md) first — it is the short version of everything
below and applies to humans and coding agents alike.
[docs/architecture.md](docs/architecture.md) is the spec;
[docs/coverage.md](docs/coverage.md) says what exists;
[OPEN_QUESTIONS.md](OPEN_QUESTIONS.md) lists the decisions the code has not
made, and how each was decided under the owner's delegation.

The working detail for coding agents is in
[docs/contributing.agent.md](docs/contributing.agent.md).

## Environment

Either open the repo in the dev container (see
[docs/dev-environment.md](docs/dev-environment.md)) or install locally:

- Rust via rustup — `rust-toolchain.toml` pins 1.98.1 and rustup fetches it.
- [`just`](https://github.com/casey/just) ≥ 1.58 and
  [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) 0.20.
- Docker, for `just test-live` (Postgres 18, Redis 8, a TLS-only Redis
  8 and MongoDB 7.0 as a single-node replica set, from `compose.test.yaml`,
  on ports 55432/56379/56380/57017; MongoDB's image is a 320 MB download,
  about 1 GB unpacked), and `openssl`
  (or LibreSSL), with which `tools/test-tls/generate.sh` writes the TLS
  Redis' test-only certificates to `.test-tls/` first.
- Node 24 (the exact version CI uses is `tools/skills-ts/.nvmrc`), for
  `just skills-ts`: it installs its packages from
  `tools/skills-ts/package-lock.json` and runs no install scripts.

## The gate

```bash
just ci        # lint, check, test, skills-check, skills-ts, doc, features, deny, test-live
```

CI runs this list's recipes as parallel jobs (`.github/workflows/ci.yml`;
`crates/meta-whatsapp-rs/tests/ci_workflow.rs` fails if one is left out), and
its `just ci` job is the required check, failing unless every job passed. A change is verified when `just ci` exits 0 on its
final head — not when a subset passes, and not when a reconstruction of the
commands passes. `just test` *skips* the live Postgres/Redis/MongoDB tests; only
`just test-live` (which sets `META_WHATSAPP_RS_REQUIRE_LIVE=1`) proves them.

## Meta's docs

`just meta-docs` mirrors Meta's WhatsApp docs as Markdown into `.meta-docs/`
(gitignored — the docs are Meta's copyrighted material; never commit them).
It asks for one page at a time, 15 seconds apart (`--delay-secs N`), and
waits out an HTTP 429 (Meta's `Retry-After`, or 60 s doubling to 30 min;
never less than the delay),
so a first crawl of the ~390 pages takes over an hour and a half. It skips
the pages already mirrored (`--force` refetches them), and
`.meta-docs/README.md` lists the pages still missing after the last run:
`just meta-docs --missing-only` retries just those.
Every field name, enum value and limit in the code must come from those
pages; copy their example payloads into tests.

## Making a change

- Adding or changing an endpoint: `.claude/skills/add-graph-endpoint`.
  Paths with ids use `client.get_at/post_at/delete_at(&[..])`, never
  `format!`.
- Adding a webhook field or message type: `.claude/skills/add-webhook-field`.
- Errors: `.claude/skills/error-tree`. Branch on `ErrorKind`, never on
  message text.
- Typst templates: `.claude/skills/typst-templates`.
- Looking up this repository's own docs and skills from a coding agent:
  the docs MCP server, `just docs-mcp`
  ([docs/dev-environment.md](docs/dev-environment.md#the-docs-mcp-server)).
  It serves our docs, never `.meta-docs/`.
- Tests use `meta_whatsapp_core::testing::ScriptedTransport` and assert method, path,
  query, auth header, exact JSON body and `remaining() == 0`.
- Secrets never reach `Debug`, logs, errors or logged URLs.
- No `unwrap`/`expect`/`panic` in library code.

## Review pipeline

Non-trivial work goes: implement → adversarial review with a distinct lens
(the `wa-sabotage-reviewer` agent: every field against the docs, every guard
mutated to prove a test catches it) → remediate → re-run the original
failure → `just ci`. Security-relevant changes (webhooks, onboarding,
tokens, OTP, crypto) also get the `wa-security-reviewer` lens.

When mutation-testing, cap each test run's memory and time (e.g.
`systemd-run --user --scope -p MemoryMax=4G timeout 180 cargo test …`) but
**never** cap the build with `ulimit -v` — it kills the linker and makes
every mutant look "killed". Bound any test that collects a stream.

## Docs and skills parity

A public API change is not done until these agree with it:

- rustdoc (every public item; module docs name the Meta pages implemented),
- `docs/architecture.md` and `docs/coverage.md`,
- `docs/parity.md`: the capability's row, updated in the same PR. Its
  category in `docs/categories.md` moves with it when it moves. The PR
  sets its item's `done = true` in `docs/data/roadmap.toml` and drops it
  from `docs/roadmap.md`. `crates/meta-whatsapp-rs/tests/docs_tables.rs`
  checks that the tables agree with each other and that the symbols
  they cite exist, not that they are true,
- the consumer skills in `skills/` (they instruct other repos' coding
  agents — a stale skill generates wrong code at scale). Re-stamp every
  skill you verified with `Verified against meta-whatsapp-rs <full sha> (<date>)`.

Say in the PR description what happened to each, with a link or
`n/a — <reason>`.

### How the consumer skills are kept true

- Each skill is `skills/<name>/SKILL.md` (flat, one job per skill, at
  most 160 lines; long tables in `references/`). Its Rust code lives in
  `skills/<name>/examples/*.rs`, compiled and tested by
  `crates/meta-whatsapp-rs/tests/skills.rs` through `tests/skill_examples/mod.rs`
  (add a `#[path]` line for a new file; the test fails until you do).
- A ```` ```rust ```` block in a skill is an excerpt of such a file (or of
  `crates/meta-whatsapp-rs/examples/*.rs`): edit the example, run `just fmt`, then
  copy the lines. The test names the block that drifted. Label every
  fence with its language (Rust is exactly `rust`); keep example files
  free of block comments, `macro_rules!` and any `cfg` but `cfg(test)`
  (in `crates/meta-whatsapp-rs/examples/*.rs`: but the `postgres` arms; they are
  built as examples, so `cfg(test)` never holds there), whose code a
  block could quote without it ever compiling. A block may not quote
  lines inside a string (plain, raw, byte or C) or a block comment of any
  example (a line comment is quoted as a comment, which is harmless), nor
  an item under a `cfg` that `--all-features` never enables (the
  `#[cfg(not(feature = …))]` arms of `crates/meta-whatsapp-rs/examples/*.rs`) or
  under a `cfg_attr` that carries a `cfg`.
- Each `references/*.md` carries a `Verified against meta-whatsapp-rs <full
  sha> (<date>)` stamp under its title, like its `SKILL.md`, checked the same
  way.
- Backticked Rust names in the prose must exist in `crates/` or in the
  skill's own examples, and `Type::member` must belong to that type;
  `skills/.allowlist` lists the few that are
  another crate's or not Rust at all. Relative links stay inside the
  skill (each is installed on its own); link anything else on GitHub.
- No `SKILL.md` outside `skills/<name>/` and `.claude/skills/<name>/`:
  the installer would offer it (a root one hides every other skill).
- `just skills-check` (part of `just ci`) checks that every stamp's commit
  is in HEAD's history: an ancestor of HEAD, or a branch commit that a
  squash commit in that history lists as `Squashed-commit: <sha>`.
- The service's skills (`skills/meta-whatsapp-rs-server*/`) speak HTTP:
  their ```` ```ts ```` blocks are excerpts of their own
  `examples/*.ts`, which `just skills-ts` type-checks against types
  generated from the committed OpenAPI document
  (`crates/meta-whatsapp-server/openapi/v1.json`); their backticked
  routes, schemas, error codes and field names, the routes of their
  `curl` lines and their JSON error bodies must be in that document, and
  their backticked environment variables must be read by the service's
  source, the binary's and its composed crates' (`crates/meta-whatsapp-rs/tests/skills.rs`). A change to the
  document updates them in the same PR.
- Developer skills in `.claude/skills/` carry `metadata: internal: true`
  so the installer does not offer them. Check what it offers from your
  checkout with `npx -y skills add <path-to-checkout> --list`: only the
  consumer skills may appear.

## Commits

[Conventional Commits](https://www.conventionalcommits.org/):
`feat(webhooks): …`, `fix(client): …`, `docs(skills): …`.

## Merging

Pull requests are **squash-merged** (every PR merged after PR #5, from
2026-09-25; PRs #1, #2, #4 and #5 were merge commits). Merge commits and
rebase merges are not used: a rebase rewrites every commit and lists none.
A squash replaces the branch's commits with one, so:

- In the CHANGELOG, docs, `OPEN_QUESTIONS.md` and code comments, cite a
  pull request as "PR #12" (a bare `#N` is an open question's number) or a
  commit already on `main`, never a commit of the branch under review: it
  will not exist on `main`.
- Skill stamps may name the branch's last code commit, as before. The
  squash commit's body must then list every commit of the PR, one
  `Squashed-commit: <full sha>` line each, which `just squash-body <pr>`
  prints (from GitHub's list of the PR's commits, with their
  `Co-authored-by:` lines); `just skills-check` accepts a stamp that a
  squash commit **on main** lists. Merge only the head you reviewed:

  ```bash
  head=$(gh pr view 12 --json headRefOid --jq .headRefOid)
  gh pr merge 12 --squash --match-head-commit "$head" --body "$(just squash-body 12)"
  ```

  A PR's own CI cannot prove this step: main's CI after the merge does.
