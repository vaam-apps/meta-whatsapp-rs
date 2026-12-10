# Roadmap

This page lists the items that stand between meta-whatsapp-rs and parity.
The owner defined parity on 2026-09-26: Meta's Cloud API, plus Zaileys'
framework features ([parity.md](parity.md)).

[docs/data/roadmap.toml](https://github.com/vaam-apps/meta-whatsapp-rs/blob/main/docs/data/roadmap.toml)
holds every item, done or open. For each, it gives the waves, the decisive
test and the parity rows the item cites. The docs tests read that file.
The roadmap as it was at commit `74a41ab` tells what landed, item by item:
[docs/roadmap.md at 74a41ab](https://github.com/vaam-apps/meta-whatsapp-rs/blob/74a41ab/docs/roadmap.md).

Each item is one pull request. The pull request:

- makes the item's decisive test hold, and `just ci` exit 0 on its final head;
- updates the item's rows in [parity.md](parity.md),
  [categories.md](categories.md) and [coverage.md](coverage.md);
- sets `done = true` in the data file and drops the item from this page.

## The service's modular split (S)

- **S13. `meta-whatsapp-server-api-cratestack` parity** After: S10.
- **S14. `meta-whatsapp-server-store-cratestack`, the hybrid** After: S9, S10, S11.
- **S15. The TypeScript client from CrateStack** After: S13.
- **S16. The default flip** After: S13, S14, S15, and U1 merged by the owner.
- **S18. `meta-whatsapp-server-store-mongodb`** After: S9, S17, M2a–M2h.

## Library batches (L)

- **L16b. WhatsApp accounts (WAAC) and Messaging Accounts as their own objects** After: nothing; the reference must exist first (phase 2, H1 2027). Parity rows: 140.
- **L23. Template groups and archiving** After: nothing. Parity rows: 153.
- **L25. The launch option shape, checked in Meta's Integration Helper** After: nothing.

## Service milestones (M)

- **M3b. Coexistence** After: M3a, L8, L11d. Parity rows: 69, 124.
- **M3g. Zero-tap templates and template previews** After: M3c. Parity rows: 98.
- **M4. Packaging** After: M2c and S15 (D20 (a) decided by the owner on 2026-11-02: yes). Parity rows: 115, 118.
- **M5c4. WABAs and accounts** After: S7, L10a, L10b, L16b. Parity rows: 126, 127, 140, 148, 152.
- **M5c5. Messaging Accounts in the service** After: S7, L16a. Parity rows: 140.
- **M5c6. Number settings: what M5c3 left** After: M5c3. Parity rows: 133, 156.
- **M5d2. Flows: the app over HTTP, a key per tenant, the rest of the API** After: M5d. Parity rows: 61, 62.
- **M5h3. A GIF header's send-time parameter** After: M5h2. Parity rows: 154.
- **M5i. In-App Signup** After: S7. Parity rows: 125.
- **M5k. The bot and broadcast APIs** After: B1, B2, B2b (the replicas' shared budget), B3, B4. Parity rows: 17, 85, 86, 87, 89, 90, 91, 92.

## Payments (P)

- **P2b. The checkout endpoint's link in the service** After: P1d, P2. Parity rows: 141.

## Done criteria for parity

- Every row of [parity.md](parity.md) that is not n/a says done for the
  library, and done or n/a for the service.
- [categories.md](categories.md) says done for every category, or gives
  the reason a part stays out (an n/a of the parity table).
- `just ci` exits 0 on `main` at that commit, with the live tests
  forced (`META_WHATSAPP_RS_REQUIRE_LIVE=1`).
- The parity-completion report goes to the owner, with everything
  decided on the way that is not an owner touchpoint, and every choice
  still left to the owner: the entries left open in
  [OPEN_QUESTIONS.md](../OPEN_QUESTIONS.md) (on 2026-09-26, #33) and
  design D5's production mode.

## Owner touchpoints

What waits for the owner before parity (AGENTS.md § Decisions);
everything else goes into the parity-completion report.

- **D20 (a)**, the BlueOak-1.0.0 licence of `minicbor`: **decided by
  the owner on 2026-11-02: yes**, for `minicbor` and `minicbor-serde`
  only. S10 added the scoped exception to `deny.toml` when CrateStack
  entered the workspace; nothing waits on the owner for it any more.
- **CrateStack 0.24.0 on crates.io.** U1–U3 are merged in the cratestack
  repository and tagged `v0.24.0` (on `2a5ef25`, 2026-12-10); its publish
  workflow had not run yet. The adoption pull request,
  [#171](https://github.com/vaam-apps/meta-whatsapp-rs/pull/171), moves
  the workspace to `~0.24.0`, sqlx through `tls-aws-lc-rs` and no SQLite
  advisory ignore. It merges once both `cratestack-api` and
  `cratestack-pg` 0.24.0 resolve from crates.io and `just ci` exits 0.
- **Publishing**: to crates.io (parity row 115) and to npm (D11, M4).
  Crate and package names and versions are permanent, and the tokens
  are the owner's.
- **D21, D22 and D24**, confirmed before the first release: after it,
  D21's per-tenant sequences are a released contract, and D22's and
  D24's deletions cannot be undone.
- **L5's erasure and its stored names**, confirmed before the first
  release: D30's scope and D31's default for a person's group messages
  (redacted, keeping their ids) decide what an erasure deletes for good
  and what it leaves, D35 what a retention keeps, and the stable
  identifiers L5 adds (D33's lock SQL, `wa_identity_links`,
  `wa_messages.sender` and its rule, the `erased` kind, migration 4's
  names: architecture.md § Stable identifiers) become permanent with
  the release. Each ships swappable today; changing one after the
  release is a data migration.
- **New stable identifiers**, confirmed before the first release: each
  store namespace or stored name an item adds after the table in
  architecture.md § Stable identifiers was last confirmed (P2's key
  scope `payments`, stored in `wa_server_api_keys.scopes`, added and
  awaiting confirmation; B2b's
  `wa.bot.pacer` and its record layout, added and awaiting
  confirmation; B3's `wa.bot.jobs`, `wa.bot.jobs.due`,
  `wa.bot.jobs.sent`, `wa.bot.jobs.message` and `wa.bot.jobs.limited`,
  with their keys' derivations and their records' shapes, added and
  awaiting confirmation before the first release; M2h's Postgres
  migration 5, "number moves": the columns
  `wa_server_numbers.attached_at` (a row from before it read as its
  WABA's start) and `wa_server_numbers.previous_tenant_released_at` with
  its default, the Unix epoch read as "a move before the records began"
  (`UNRECORDED_MOVE`, failing closed), and the table
  `wa_server_number_tombstones` with its columns and its `ON DELETE SET
  NULL` rule, and the trigger `wa_server_numbers_released` with its
  function `wa_server_number_released()` (added by M2a's review), added
  and awaiting confirmation; S2b's Postgres
  migration 4, "waba moves": the columns `wa_server_wabas.generation` and
  `wa_server_wabas.previous_tenant_unbound_at` with its default, the Unix
  epoch read as "a move before the records began" (`UNRECORDED_MOVE`),
  and the table `wa_server_waba_tombstones` with its columns and its
  `ON DELETE SET NULL` rule, added and awaiting confirmation; L11d's
  `wa.es.coexistence` and its record layout, added and awaiting
  confirmation; L8's SQLite migration 1, its tables and columns, and its
  Redis conversation layout, added and awaiting confirmation; and L21a's
  `wa.webhook.deadletter` and `wa.webhook.deadletter.contact`, with their
  keys' derivations and their records' shapes, added and awaiting
  confirmation before the first release; M2e's Postgres migration 7,
  "received media": the column `wa_server_events.media_id` (no default:
  `NULL` for the rows before it, and for those a previous release's
  replica inserts) and its partial index `wa_server_events_media_idx`,
  added and awaiting confirmation; M3d's `wa.server.registration`
  namespace, its keys `<budget>:<phone_number_id>` and its record
  `{"v":1,"since","count"}`, ephemeral, added and awaiting confirmation;
  M2b's Postgres channel
  `wa_server_events` and its payload `<sequence> <tenant>`, not stored
  but what replicas of two releases must agree on, added and, the
  coordinator having decided them as built (D40), awaiting confirmation
  before the first release; M3c's tenant OTP settings, the
  key `otp` of `wa_server_tenants.settings` and its version 1 layout,
  and the label `meta-whatsapp-server/otp-fingerprint/v1` the issue's
  idempotency fingerprint is keyed with, added and awaiting
  confirmation; M3c's review's shared issue log, the namespace
  `wa_server.otp.shared_rate`, its key's derivation and record, and the
  label `meta-whatsapp-server/otp-shared-limit/v1`, added and awaiting
  confirmation; M3a's migration 6, `signup`, its tables
  `wa_server_signup_attempts` and `wa_server_vault_records`, their
  columns and the kinds `waba` and `business`, added and awaiting
  confirmation; M2d's number events, their types `number_connected`,
  `number_disconnected` and `number_reconnect_required`, the `reason`
  values `tenant_disconnected`, `operator_unbound`,
  `partner_app_uninstalled` and `account_deleted`, and their outbox
  key's label `meta-whatsapp-server/number-event/v1` with its layout
  (design D80, D83, decided by the coordinator), added and awaiting
  confirmation; M2f's migration 8, `erasure`: the column
  `wa_server_events.contacts` and its partial GIN index
  `wa_server_events_contacts_idx`, the key scope `erasure`, the erasure
  journal's target `erasure_journal`, its layout, its HMAC's input
  `<phone_number_id>|<contact>`, the `era_` id and the audit action
  `customer_erased`, added and awaiting confirmation;
  M2c's migration 9, `webhooks out` (numbered after M2f's
  8), its tables `wa_server_webhook_endpoints` and
  `wa_server_webhook_deliveries`, their columns, indexes and stored
  values, the sealed secret's format and its associated data
  `wa-server/webhook-secret/v1`, the ids `whe_` and `whd_`, the ping's
  body and `WA_SERVER_DATA_KEY_ID`'s default (design D105, D110, decided by
  the coordinator,
  architecture.md § Stable identifiers), added and awaiting
  confirmation; S9's MongoDB outbox
  collections `wa_server_events`, `wa_server_event_streams` and
  `wa_server_wabas`, their fields and their index names, added by a spike
  composed into no binary and awaiting confirmation, which S18 may still
  change before then; S17's MongoDB library adapters' collections
  `wa_kv`, `wa_messages`, `wa_conversations`, `wa_window_events`,
  `wa_thread_owners`, `wa_synced_contacts` and `wa_identity_links`,
  their fields (`appends`, `purge_after` and `claim` among them), their index
  names and the key/value version's encoding, added and awaiting
  confirmation; S10's binary feature `api-cratestack`, the crate
  `meta-whatsapp-server-api-cratestack` and its procedure's wire name and
  fields (`POST /$procs/version`: `server`, `meta_whatsapp_rs_revision`,
  `graph_api_version`, `api_version`), added and served by nothing yet,
  awaiting confirmation), for the same reason as L5's.
- **How far an erasure reaches in the service** (M2f, design D89 and
  D90): the coordinator decided the narrow default, the calling tenant's
  own data only. Two wider reaches are irreversible deletions beyond the
  caller's own data, so whether to add either is the owner's open
  choice: (a) the number's operator-only outbox rows naming the person
  (today left to the outbox's retention, 7 days by default); (b) on a
  number moved from another tenant, the previous holder's hidden inbox
  records of the person (today such a number is refused, `409
  erasure_crosses_binding`, and the operator erases there through the
  library). Either could ship swappable, as a deployment setting off by
  default or as an operator-only route over the same `Erasures`; and
  erasing from the binding epoch on, without (b), needs a time-bounded
  erasure in the library first (a new `ConversationStore` method, every
  adapter's).
- **CC0-1.0 for the MongoDB driver** (S9, then S17 and S18): the
  `mongodb` crate reaches `tiny-keccak` (CC0-1.0, a public-domain
  dedication, compiled into a proc-macro that runs at build time)
  through `macro_magic` and `const-random`. **Decided by the owner on
  2026-11-02: yes**, CC0-1.0 allowed in `deny.toml`'s `allow` list (S9
  adds it, with the decision's date beside it), so `just deny` passes
  with the driver a normal dependency.
- **A scope of its own for deregistering a number** (M3d, design D68):
  the coordinator decided the scope `numbers`, a confirmation in the body
  and an audit event; a separate scope would be a new stored name (keys
  keep their scopes), so whether to add one is the owner's.
- **Zero-tap authentication templates** (M3c, M3g): creating one sets
  Meta's `zero_tap_terms_accepted`, an acknowledgement of the WhatsApp
  Business terms for zero-tap and of the customers' expectation of an
  automatic fill. M3c refuses it on the service's authentication route;
  whether a tenant may accept them through the service, as an explicit
  and audited action off by default, is the owner's (AGENTS.md §
  Decisions, legal acts). The generic `POST /v1/wabas/{waba_id}/templates`
  passed Meta's JSON through, a zero-tap button with the field included,
  from M1b; M3c's review closed it (`422` on
  `zero_tap_terms_accepted`), so neither route accepts the terms until
  the owner decides.
- **OPEN_QUESTIONS #46**, a number under several Messaging Accounts
  (Meta's account model evolution): keying the service's numbers by
  `(waba_id, phone_number_id)` is a primary-key migration of stored
  data. Until the owner answers, one binding holds a number (design
  D37, M5c5). Asked with the release questions, or when Meta publishes
  phase 2's webhooks (L16b), whichever comes first.
- **The token vault's stored format**, if S2's last attach window is to
  close: a vault record naming the binding it was stored under would let
  a take-back tell its own token from another tenant's stored in the
  microseconds between an attach's binding check and its store
  (design §8.1, S2's "Left"). The record's format is stored data under
  `wa-rs/token-vault/v1`, so changing it is a data migration: the
  owner's, and asked with the release questions, not before.
