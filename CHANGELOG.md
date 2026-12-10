# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[SemVer](https://semver.org/) once published.

## [Unreleased] — 0.1.0

First feature set. See [docs/coverage.md](docs/coverage.md) for the full
matrix, [docs/parity.md](docs/parity.md) and
[docs/roadmap.md](docs/roadmap.md) for what is missing and the plan, and
[OPEN_QUESTIONS.md](OPEN_QUESTIONS.md) for the decisions (all but one
decided on 2026-09-26; #46, added on 2026-10-26, is left open too).

### Changed (CrateStack 0.24)

- **CrateStack 0.23.1 → 0.24.0**, the release that carries upstream U1–U3:
  every `cratestack*` requirement moves to `~0.24.0`.
  `meta-whatsapp-server-store-cratestack` turns on `cratestack-pg`'s new
  `tls-aws-lc-rs` feature, so its sqlx connects through rustls on aws-lc-rs,
  the provider the rest of the tree uses, and no longer through `ring`.
  CrateStack's HTTP client still brings `ring`, so the binary still installs
  aws-lc-rs as the process default at start (D20 (b)).
- **sqlx 0.9.1**: CrateStack requires `~0.9` now (U3), so the lock moves
  off 0.9.0, and with it the bundled SQLite past 3.54.0.
  `deny.toml` no longer ignores RUSTSEC-2026-0459.

### Changed (SQL in `.sql` files)

- **The SQLite adapters' statements are `.sql` files**:
  `SqliteKvStore` and `SqliteConversationStore` run the 58 statements under
  `crates/meta-whatsapp-adapters/sql/sqlite/` (`kv/`, `conversation/` and
  its `erase/`, `purge/`, `trim/`, and `begin_write.sql`), one per file,
  embedded with `include_str!` and rendered for the store's `TablePrefix`
  once at construction; no SQL text is left in their Rust. SQLite has no
  stored procedures: the write transactions (`BEGIN IMMEDIATE`) still chain
  the statements from Rust, unchanged, and no migration is added. A test
  checks that every file names its tables through `{prefix}`, holds one
  statement, leaves no placeholder once rendered and is embedded by a
  store. No behaviour changes.
- **The Postgres adapters' statements are `.sql` files**:
  `PostgresKvStore` and `PostgresConversationStore` run statements from
  `crates/meta-whatsapp-adapters/sql/postgres/{kv,conversation}/*.sql`,
  one per operation and page shape, embedded with `include_str!` and
  rendered for the `TablePrefix` once per store; no SQL text is built in
  Rust any more (the variable shapes were already arrays or fixed
  alternatives). **Migration 5** (`conversation functions`) adds
  `<prefix>conversation_purge_v1(timestamptz, text)` and
  `<prefix>conversation_trim_v1(bigint, text)`, which `purge_before` and
  `trim_conversations` now call: one round trip instead of four, the same
  purge lock taken first, the same statements. It changes no table; an
  instance of the previous revision keeps working beside it, but its
  `migrate` refuses the migrated database (`VersionMissing(5)`). The
  function names are stable identifiers (a change is a `_v2`), confirmed
  by the owner on 2026-12-09.
- **`meta-whatsapp-server-store-postgres`: every statement is a file** of
  its `sql/<area>/<operation>.sql`, embedded with `include_str!` (no SQL
  text, `format!` or column-list constant left in its Rust), and the
  `doctor` command's existence check is `meta-whatsapp-server`'s
  `sql/doctor/table_exists.sql`. Migration 12 (`store functions`) adds
  seven functions, each one call for what a transaction ran one round
  trip at a time, with the same statements, order, locks, answers and
  error classes: `wa_server_tenant_delete_v1`,
  `wa_server_idempotency_claim_v1` and
  `wa_server_admin_idempotency_claim_v1`, `wa_server_event_insert_v1`
  (the outbox insert, its 2 s `lock_timeout` a setting of the function),
  `wa_server_webhook_endpoint_create_v1`, `wa_server_webhook_fan_out_v1`
  and `wa_server_webhook_settle_v1` (stable identifiers, confirmed by
  the owner on 2026-12-09). The expand-only check now searches only trigger
  functions' bodies and the statements, and allows `CREATE FUNCTION
  wa_server_<area>_<op>_v<n>`, never `CREATE OR REPLACE` or `DROP`.

### Changed (CrateStack 0.23)

- **CrateStack 0.17.2 → 0.23.1** (roadmap S12's upgrade path): every
  `cratestack*` requirement moves to `~0.23.1` (the workspace's
  `cratestack-api`, `meta-whatsapp-server-store-cratestack`'s
  `cratestack-pg`), the lock resolves them all to 0.23.1, and CrateStack's
  `chrono` dependency gives way to `jiff`. Neither adapter's code changes:
  the `version` procedure and the system-principal spike compile and pass
  as they were. Not served yet (S13), so nothing changes on the wire.
- **serde_json 1.0.157** (RUSTSEC-2026-0649, -0650, -0659) and serde
  1.0.230 (1.0.229 was yanked).
- **`deny.toml` ignores RUSTSEC-2026-0459** (the SQLite that sqlx-sqlite
  0.9.0 bundles) until CrateStack relaxes its `sqlx = "=0.9.0"` pin
  (roadmap U3) and the workspace moves to sqlx 0.9.1; only the deployer's
  own database file is ever opened.

### Added (roadmap M5k, slice 2)

- **The bot over HTTP** (roadmap M5k; D460 to D467, decided by the coordinator
  on 2026-11-07 under the owner's delegation, swappable): a new scope `bot` and
  seven routes under `/v1/numbers/{pn}`: `GET` and `PUT …/bot` (the bot is
  off until switched on; its owners and banned senders) and `GET`, `POST
  …/bot/rules` (an `Idempotency-Key`), `GET`, `PUT`, `DELETE
  …/bot/rules/{rule_id}`. A rule is declarative, evaluated by the service
  on the number's inbound messages: a command by prefix and name, a keyword
  (whole or contained), a tapped button or list row by id, or anything; a
  text, a template (or, outside the 24-hour window, the rule's own
  template) or a generated help; a chat kind, owners only, a per-user
  cooldown; ordered by priority. Every word is literal text, never a
  pattern. Each answer is claimed with a marker before it is sent, so a
  redelivered webhook, a second replica or a retry never answers twice; it
  is paced in the broadcasts' budget and sent as the inbox sends a reply.
  No new port, table or migration. New variables `WA_SERVER_BOT_MAX_RULES`
  (50) and `WA_SERVER_BOT_MAX_MESSAGE_AGE_SECONDS` (3600), and store
  namespaces `wa.server.bot` and `wa.server.bot.reply`, pending the owner's
  confirmation before the first release. The OpenAPI document gains 7
  operations, 9 schemas, the scope and the tag (additive). The library:
  nothing changes; `meta_whatsapp_server_core::inbound::MessageActions` is
  the pipeline's new hook.

### Added (roadmap M5c6, a slice)

- A WABA's health status and a number's webhook override in the service
  (design D440 to D445, the coordinator's decisions of 2026-11-07, swappable). `GET
  /v1/wabas/{waba_id}/health-status` answers the caller's own WABA only
  (another tenant's is `404`, nothing asked of Meta) with the entities the
  tenant owns or already holds. `GET`, `PUT`, `DELETE
  /v1/numbers/{pn}/webhook-override`: the `PUT` takes a new
  scope of its own, `webhook_override` (not granted by `numbers`; reading and
  clearing stay `numbers`'), and is `403 feature_not_available`, Meta not
  asked, unless the deployment sets the new
  `WA_SERVER_NUMBER_WEBHOOK_OVERRIDE=on` (off by default); its URL is
  checked as a webhook endpoint's is (`https`, no credentials, the operator's
  allow-list, every resolved address allowed) before anything is sent, in the one serialization the check read, and ids of other nodes in a health entity's texts are withheld; the
  verify token, the URL and Meta's texts are in no log or audit event; the
  set and a refused set are audited (`webhook_override_set`,
  `webhook_override_refused`); clearing (`webhook_override_cleared`) is
  never gated. The OpenAPI document gains four operations, three schemas and
  a scope name (additive). The library needed nothing new.

### Added (roadmap M5k, slice 1)

- **The broadcast API over HTTP** (roadmap M5k; D420 to D427, the coordinator's decisions of 2026-11-07, swappable): a new scope `broadcasts` and
  `POST /v1/numbers/{pn}/broadcasts` (a template for up to 1,000 people
  named by phone and/or BSUID, with parameters of their own, checked as a
  send is; `202`; an `Idempotency-Key` for the whole broadcast),
  `GET …/broadcasts/{broadcast_id}` (state and counts, with Meta's error
  codes for the failures, never a person or a message) and `POST
  …/broadcasts/{broadcast_id}/cancel`. Over the bot crate's durable jobs
  and shared pacer on the backend's key/value store: no new port, table or
  migration. Paced at `WA_SERVER_BROADCAST_RATE` (10 a second) for each
  number across every replica; each person sent at most once across
  restarts. New variables `WA_SERVER_BROADCAST_RATE`,
  `WA_SERVER_BROADCAST_MAX_RECIPIENTS`, `WA_SERVER_BROADCAST_MAX_CONCURRENT`
  and `WA_SERVER_BROADCAST_WORKERS`, and store namespaces
  `wa.server.broadcast`, `wa.server.broadcast.tenant` and
  `wa.server.broadcast.progress`, pending the owner's confirmation before
  the first release. The OpenAPI document gains 3 operations, 3 schemas, the
  scope and the tag (additive).

### Added (roadmap M5e2)

- Calling, what M5e did not route (design D410 to D416, decided by the
  coordinator on 2026-11-07 under the owner's delegation, each swappable). The library: `Media::upload_with`
  takes `UploadOptions` (a `use_case`, a description) and
  `UploadOptions::voicemail_announcement()` sends Meta's
  `use_case=call_voicemail_announcement`; `Media::upload` is unchanged and
  sends neither. The service: `GET
  /v1/numbers/{pn}/call-settings/sip-credentials` reads a SIP server's
  password behind a new scope, `call_credentials` (no key holds it unless
  given) **and** `WA_SERVER_CALL_SIP_CREDENTIALS=on` (off by default: `403
  feature_not_available`, Meta not asked); `Cache-Control: no-store`, its own
  audit event `call_sip_credentials_read`, the password in no log, audit
  event, error or idempotency record. `POST
  /v1/numbers/{pn}/call-settings/voicemail-announcement` uploads an
  Ogg/Opus file (`201 {media_id}`, an `Idempotency-Key`, audited as
  `call_voicemail_announcement_uploaded`). The permission request message is
  the send route's and was routed already; a call's recording and
  transcript download through the media route, whether Meta serves them to
  `?phone_number_id=` being open (D414). The scope, the setting, the two
  routes and the two audit actions are pending the owner's confirmation
  before the first release. The OpenAPI document is additive only. No legal
  act.

### Changed (breaking, roadmap L20b)

- **`#[non_exhaustive]` on every response struct, webhook payload
  struct and open enum** (roadmap L20b; OPEN_QUESTIONS #28, decided
  2026-09-26): 218 structs in `meta-whatsapp-client` and
  `meta-whatsapp-webhooks` and `MessageProductType` gained it, the
  macro's enums already had it. Outside those crates a struct literal of
  one of them no longer compiles, nor does an exhaustive destructure
  (add `..`); build test values from JSON (`serde_json::from_value`) or
  from `Default` and field assignment. Request types (Flow JSON, template
  definitions and sends, payment and checkout message parameters, the
  calling settings, the endpoints' answers) stay open; the exceptions
  are listed with their reasons in
  `crates/meta-whatsapp-rs/tests/non_exhaustive.rs`, a source scan that
  fails on a response or webhook struct, or an open enum, without the
  attribute. The rule is in `docs/architecture.md`. `MediaInfo::new(id,
  url)` builds the one input of `Media::download_with_info` that a media
  webhook leaves callers to build.

### Added (roadmap M5h2)

- **What M5h did not route** (rows 136, 137; D430 to D435, decided
  2026-11-07): three admin routes. `POST
  /v1/admin/businesses/{business_id}/max-price-agreement/state` reads the
  max price agreement's state with the operator's `token` in the body and
  answers `{status}`: Meta's answer names the signer, the service's never
  does, and the signer and the token are in no log or error, and an answered read is audited (`max_price_agreement_read`). `POST
  /v1/admin/partners/businesses/{business_id}/marketing-onboarding` is the
  partner Intent API (an invitation to a business's admins to accept the
  Marketing Messages API's terms, not the acceptance): gated as a legal act
  (`WA_SERVER_LEGAL_ACTS`, the new operation `request_marketing_onboarding`
  in `is_legal_admin_act`), once (it takes an `Idempotency-Key`), audited `marketing_onboarding_requested`.
  `GET /v1/admin/partners/client-wabas` lists the client WABAs by
  onboarding status. OpenAPI additive only (three paths, six schemas).
  A GIF header's send-time parameter stays open (roadmap M5h3): no page shows it (D435).
  All names pending the owner's confirmation before the first release.

### Added (roadmap M2j)

- **A connection pool for webhooks out** (roadmap M2j; D400 to D404): `HyperSender` keeps connections idle between attempts and
  reuses one only for the address that attempt's own fresh lookup was
  checked at, the same port, host name and scheme, after the allow-list
  check; 30 s idle, 2 per destination, 64 destinations. New variables
  `WA_SERVER_WEBHOOK_POOL` (`on`; `off` opens one connection per
  attempt, as before), `WA_SERVER_WEBHOOK_POOL_IDLE`,
  `WA_SERVER_WEBHOOK_POOL_PER_DESTINATION` and
  `WA_SERVER_WEBHOOK_POOL_DESTINATIONS`, pending the owner's confirmation
  before the first release. The library's `PoolSettings` and
  `HyperSender::with_pool` are in `meta-whatsapp-server-http`.

### Added (roadmap M5f3)

- **The group records go with the binding** (roadmap M5f3; D380-D382): a per-number index beside `wa.server.group`
  (`wa.server.group.index`, hashed shards, no `KvStore` change) lets the
  service purge a number's records when its WABA is unbound (a tenant's
  disconnection, a tenant's deletion, the operator's unbind, Embedded
  Signup's offboarding), and `DELETE
  /v1/admin/numbers/{phone_number_id}/group-records` purges the records of
  one number that is not bound, on the operator's request (audited
  `group_records_purged`; a bound number is refused, `409
  number_still_bound`, a new code, with nothing deleted; OpenAPI additive).

### Changed (roadmap M2l)

- **The webhook fan-out reads events' ids, not their data** (roadmap
  M2l; D106): `Outbox::headers_after` answers the sequences, ids, tenants
  and types after a cursor without the data (Postgres selects only those
  columns, MongoDB projects them), and `Dispatcher::fan_out` uses it; it
  paged up to 8 MiB of data a round per endpoint to learn the ids. The
  delivery attempt still reads its event whole by id. No migration, no
  API change. **Breaking for an `Outbox` implemented outside this
  repository** (before the first release): `headers_after` is a required
  method (`HeaderPage::from_page` answers it from `page`, reading the
  data).

### Added

- **A number's business public key, and a Flow's uploaded media** (roadmap
  M5d2, second slice; decisions D450 to D458, implementer's proposals,
  not decided, 2026-11-08): the library's `UpdateFlow::application_id`,
  `Flow::health_status` (and `FlowDetails::health_status`, typed with the
  common `HealthStatus`) and `Rsa2048PublicKey` (a 2048-bit RSA public
  key in PEM, parsed without a crypto library, for validating and
  comparing); `PUT` and `GET /v1/numbers/{pn}/business-public-key` (scope
  `flows`; the key validated before any request, `422` on `flow_key` when
  the tenant's Flow key exists and the key is not its public half unless
  `allow_flow_key_mismatch`; audited as `business_public_key_set` with
  the key's SHA-256); `POST /v1/wabas/{waba_id}/flow-media` (a user's
  uploaded file downloaded from the CDN, verified and decrypted; the URL
  must be `https` on a listed host **name**, `*.whatsapp.net` unless the
  new `WA_SERVER_FLOWS_MEDIA_HOSTS` lists others, resolving to public
  addresses only; no credential, no redirect followed, 25 MiB, four at
  once; nothing returned unless every hash and the HMAC matched; audited
  as `flow_media_downloaded`, size only); and `application_id` on `PATCH
  /v1/wabas/{waba_id}/flows/{flow_id}`. Additive to the OpenAPI document.
  The routes, operation ids, the setting and the three audit actions are
  pending the owner's confirmation before the first release. No
  migration.
- **A Flow key per tenant** (roadmap M5d2, first slice; decisions D370 to
  D374, 2026-11-07): the library's
  `TokenVault::store_flow_key`, `flow_key`, `delete_flow_key` and
  `holds_flow_key` (a sealed vault record `flow-key/<WABA_ID>` naming its
  owner, re-sealed by `TokenVault::rotate`); `PUT`, `GET` and `DELETE
  /v1/wabas/{waba_id}/flow-key` (scope `flows`; the `PUT` takes an
  `Idempotency-Key` over the public half's digest; audited as
  `flow_key_set` and `flow_key_deleted`; additive to the OpenAPI document);
  the Flows data endpoint decrypts with the tenant's own key first, the
  deployment's only if the new `WA_SERVER_FLOWS_DEPLOYMENT_KEY_FALLBACK`
  (`allow` by default, or `deny`) allows it, and the endpoint no longer
  depends on `WA_SERVER_FLOWS_PRIVATE_KEY`. The record's name, the setting,
  the route, the operation ids and the two audit actions are pending the
  owner's confirmation before the first release. No migration.
- A webhook endpoint made with a platform key may name `tenants` (one to
  ten): it receives those tenants' events, each delivery read in its own
  tenant's stream (roadmap M2m; migration 11).
- A platform key's webhook endpoint is deleted, has its secret rotated or
  is pinged only while its set of tenants is the one the key's reach was
  checked against, as its update already was (roadmap M2m, D342); a set
  another key changed meanwhile answers `404`.

### Added (roadmap M2i)

- **Re-sealing the webhook secrets** (roadmap M2i; choices D320-D324,
  decided by the coordinator on 2026-11-06 under the owner's delegation,
  swappable): `meta-whatsapp-server webhooks
  reseal` and `POST /v1/admin/webhooks/reseal` (admin key, audited as
  `webhook_secrets_resealed`; the names pending the owner's confirmation
  before the first release) seal every endpoint's secret and previous
  secret again under the active `WA_SERVER_DATA_KEY`, batch by batch, each
  row written only if its sealed values are still the ones read (a
  secret rotation landing meanwhile is not overwritten). They answer
  counts (`endpoints`, `resealed`, `current`, `changed`) and the ids of
  endpoints no listed key opens (`failed`), never a secret; a repeat
  re-seals nothing; the command exits non-zero until `changed` and
  `failed` are empty, when the old key can leave
  `WA_SERVER_DATA_PREVIOUS_KEYS` (the server guide's "Rotating the data
  key"). `WebhookStore` gains `all_endpoints` and `reseal_secrets` (a
  compare-and-set on both sealed values), implemented by the memory and
  Postgres backends and held by the conformance suite; no migration.
  **Breaking for a `WebhookStore` implemented outside this repository**
  (before the first release): both are required methods.

### Fixed

- The service sends every legal act exactly once: the compliance
  information declaration (which the library marks idempotent, so the
  default retry policy could replay it after a timeout), the partner and
  billing acts, the template insights confirmation and the max price agreement now go through
  `number_settings::legal_client`, a client with `RetryPolicy::NONE`
  (design D192, D231, D250). The library's markings are unchanged.

### Added (roadmap L29)

- **The Messaging Account on the calling actions** (roadmap L29, parity row
  140; from Meta's `account-model-evolution/messaging#calling-api` and the
  `calling` pages, read on 2026-11-06). Library:
  `Client::calling(..).messaging_account_id(WabaId)` names the Messaging
  Account in the body of `connect`, `pre_accept`, `accept`, `reject` and
  `terminate` (a JSON string, as the pages' examples show), checked as
  digits before any request; unset, no key is sent. Additive (no struct
  gained a field). Service (choices D310-D313, decided by the coordinator
  under the owner's delegation, swappable): the call routes name the number's binding's WABA id on every
  action under `WA_SERVER_SEND_MESSAGING_ACCOUNT_ID` (the sends' setting, on);
  a body naming the field, or the deprecated alias, is `422 invalid_request`.
  No new setting, scope, route, error code or stored name; the OpenAPI
  document is unchanged.

### Added (roadmap M5g2)

- What M5g did not route (design D280 to D287, decided by the
  coordinator under the owner's delegation, swappable; names pending the owner's confirmation before
  the first release): `GET /v1/wabas/{waba_id}/catalogs/{catalog_id}/product-sets`,
  `…/product-sets/{set_id}` and `…/products/{product_id}` (a set or a
  product of another catalog is `404`, with only the checks sent), the
  products edge's `filter` (Meta's documented rules, parsed and bounded,
  `422` with zero requests), `GET …/analytics/template-groups` (each
  group found to be the WABA's first), and the two switches
  `POST …/analytics/template-insights` (**a legal act**: off until
  `WA_SERVER_LEGAL_ACTS=on`) and `PUT …/analytics/templates/{template_id}/click-tracking`,
  each under an `Idempotency-Key`, audited, answering no text of Meta's.
  Six operations, no new scope; OpenAPI additive.

### Added (roadmap M2k)

- The webhooks-out backlog on `/metrics`: the gauges
  `wa_server_webhooks_out_pending_deliveries` and
  `wa_server_webhooks_out_oldest_due_age_seconds`, with no label (design D300
  to D302, coordinator's decisions, swappable; the two names pending the owner's
  confirmation before the first release),
  read when scraped through a new `WebhookStore::pending` (a port method:
  **upgrade:** a `WebhookStore` implemented outside this repository adds it;
  memory and Postgres have it, no migration) and `WebhookEndpoints::backlog`.

### Added (roadmap M5f2)

- **Group pictures, in the service** (roadmap M5f2, parity row 76 now done
  in the service; choices D260-D264, decided by the coordinator on 2026-11-06
  under the owner's delegation, swappable; from Meta's `groups/reference` page ("Update group
  settings"), read on 2026-11-06). `PUT
  /v1/numbers/{pn}/groups/{group_id}/picture` (operation
  `set_group_picture`, scope `groups`; the name pending the owner's
  confirmation): a form of one field, `file`, a JPEG of at most 5 MiB that
  is square and at least 192 by 192 pixels, answered `204`. The group is
  found among the number's first (`404` before the vault is read, a slot
  taken or the body read); the body then takes a slot of the media
  uploads' pool, is read no further than 5 MiB, and is judged by its bytes
  (the JPEG signature and the frame header's size, no image decoded and no
  new dependency): anything else is `422` on `file` or `413
  media_too_large`, with no request to Meta. No `Idempotency-Key`; audited
  as `group_picture_set` without any trait of the file. The OpenAPI
  document is additive only.

### Added (roadmap M5c5)

- **The Messaging Account a send bills, in the service** (roadmap M5c5,
  parity row 140's service side partial; choices D270-D273, decided by the
  coordinator on 2026-11-06 under the owner's delegation, swappable; from Meta's `account-model-evolution`
  and `account-model-evolution/messaging` pages, read on 2026-11-06). A send
  from a bound number (`POST /v1/numbers/{pn}/messages` and an inbox reply)
  names its binding's WABA id as `messaging_account_id`, which Meta requires
  once the token reaches several Messaging Accounts on the number (phase 2,
  H1 2027). A caller cannot choose it: a body naming it, or Meta's
  deprecated alias, is `422 invalid_request`. New setting, pending the
  owner's confirmation before the first release:
  `WA_SERVER_SEND_MESSAGING_ACCOUNT_ID` (`on` by default; `off` sends none,
  as before). The guide says how a number shared by several Messaging
  Accounts is held: one binding, the latest same-tenant attach is the one
  billed, another tenant's is `409 waba_owned_by_another_tenant`. The OTP
  issue names it too, through a new option of the library's `OtpService`
  (`messaging_account_id`, additive). Not named yet: the calling actions
  (named since roadmap L29, above), and the marketing
  send, whose Meta pages document no such field. Several bindings per number stay OPEN_QUESTIONS #46
  (the owner's). No new scope, route, error code or stored name; the
  OpenAPI document is unchanged.

### Added (roadmap M5h)

- The service's Marketing Messages API, max price and Click-to-WhatsApp
  welcome message sequences (`meta_whatsapp_server_core::marketing`; design
  D230 to D235, decided by the coordinator on 2026-11-06 under the
  owner's delegation, swappable): a new scope `marketing`, fourteen tenant operations on eight
  paths (`POST /v1/numbers/{pn}/marketing-messages`;
  `/v1/wabas/{waba_id}/marketing/onboarding`, `…/cloud-api-marketing`,
  `…/template-duplicates`, `…/reach-estimates`,
  `…/templates/{template_id}/max-price`; `/v1/wabas/{waba_id}/welcome-sequences`
  and `…/{sequence_id}`), each template or sequence looked for in its
  WABA's own first (`404` with only the lookup sent), the creations under
  an `Idempotency-Key`, the changes audited (seven new actions), Meta's
  texts withheld where they may quote a parameter or a welcome message.
  **The max price beta agreement is a legal act**
  (OPEN_QUESTIONS #45): its own admin route,
  `POST /v1/admin/businesses/{business_id}/max-price-agreement`, off until
  the deployment sets `WA_SERVER_LEGAL_ACTS=on` (`403
  feature_not_available`, nothing asked of Meta), then one request with the
  operator's own token and one audit event naming the admin key
  (`max_price_agreement_signed`; never the signer's name or email); no
  other route sends it. A GIF template header passes through template
  creation. New: the scope `marketing` (additive in the OpenAPI document's
  `Scope`), `Operation` ids, `AdminOperation` and
  `number_settings::is_legal_admin_act`, the audit actions; the names are
  pending the owner's confirmation before the first release.

### Added (roadmap M5j3)

- **Idempotency on the pool's `add` and `request-code` and on the hosted
  claim** (roadmap M5j3, design D292 done, D350 and D351): `POST /v1/admin/pre-verified-numbers`,
  `POST /v1/admin/pre-verified-numbers/{id}/code` and
  `POST /v1/admin/signup/hosted` take an optional `Idempotency-Key`, scoped
  to the admin key as M5j2's: the same key and body after a `504` is one
  request to Meta (a second code is a second message), another body (or
  another number) is `422 idempotency_key_reused`. The hosted claim keeps its
  one-claim rule: a failure that proves nothing was sent puts the arrival
  back and frees the key; its `pin` is in the fingerprint only as present.
  Additive in the OpenAPI document (the header and the `504`/`409`/`422`
  descriptions); no migration, no new stored name.
- A hosted claim that failed in the service after Meta onboarded the WABA
  (the WABA moved before the connection was confirmed) now answers its `503`
  with `may_have_been_sent: true`, so a key keeps it instead of releasing it
  and running the onboarding at Meta again.

### Added (roadmap M5j2)

- **Idempotency on the operator's creating POSTs** (roadmap M5j2, design
  D255 done, D290 to D294, the coordinator's decisions under the owner's delegation, swappable): the business
  verification submission (`POST /v1/admin/partners/business-verifications`)
  and the solution creation (`POST /v1/admin/partners/solutions`) take an
  optional `Idempotency-Key`, scoped to the **admin key** (records under
  `admin/<key id>`, a name no tenant can be given; never visible to a
  tenant's key or to another admin key): the same key and body after a
  `504` is one request to Meta, another body is `422
  idempotency_key_reused`. The record keeps the answer, never the request
  (no document), and the gate answers before the key. `idempotency::run_admin`
  in the core, `Grant::idempotent_admin` over HTTP. Postgres migration 10
  (`admin idempotency`) adds `wa_server_admin_idempotency`, a table of the
  operator's records with no foreign key to the tenants; the namespace and
  the table are pending the owner's confirmation before the first release.
  The OpenAPI change is additive (the header parameter on two routes). The hosted claim's and the pool's keys are roadmap M5j3.

### Added (roadmap M5j)

- **Partner APIs, in the service** (roadmap M5j, parity rows 143 to 147
  now done in the service; choices D250-D257, decided by the coordinator on
  2026-11-06 under the owner's delegation, swappable; from Meta's `solution-providers/partner-led-business-verification`,
  `solution-providers/multi-partner-solutions`, `solution-providers/support/adding-waba-to-mps`,
  `reference/user/assigned-whatsapp-business-accounts-api` and
  `pricing/change-billing-currency`, read on 2026-11-06). The operator's
  routes under `/v1/admin/partners` (the deployment's partner business and
  system token): business verification submissions and their list,
  Multi-Partner Solutions (create, list, read, partners, accept, reject,
  deactivation request, accept, reject), the app's client businesses and a
  system user's assigned WABAs (a submission's body is bounded at 21 MiB; the
  gate is answered before the body is read). A tenant's, in a new scope, `partners`
  (a stored name, pending the owner's confirmation before the first
  release): a WABA's business verification status, solution migration
  intents (create with an `Idempotency-Key`, read back only when they name
  the WABA) and billing currency or payment method migrations (start,
  read, resume; the service remembers each migration's WABA and tenant
  under `wa.server.billing_migration`, so another WABA's is `404` with Meta
  not asked). **Seven calls are legal or irreversible acts** (a business
  verification submission, accepting, rejecting and accepting the
  deactivation of a solution, a solution migration intent, a billing
  migration's start and its resumption): off until the deployment sets
  `WA_SERVER_LEGAL_ACTS=on`, `403 feature_not_available` before any
  request to Meta otherwise, audited, never taken by another route. The
  solution token is never served; documents, names, tokens and Meta's
  texts are in no log, error or audit event. Not offered: moving a number
  between partners (Meta: unsupported on the new account model). A new
  skill, `meta-whatsapp-rs-server-partners`.

### Added (roadmap M5e)

- **Calling, in the service** (roadmap M5e, parity rows 74, 75, 134 and 135
  now done in the service, row 107 partial until M5g2; choices D210-D219,
  proposed by the implementer, not decided, swappable; from Meta's
  `calling`, `calling/call-settings`, `calling/user-initiated-calls`,
  `calling/business-initiated-calls`, `calling/user-call-permissions`,
  `calling/call-recording`, `calling/call-transcription` and `analytics`
  pages, read on 2026-11-06). A new scope, `calls`, and eight operations
  under `/v1/numbers/{pn}`: `call-settings` (read, change), `call-permissions`
  (by phone number and/or BSUID), `calls` (place a call with the caller's
  SDP offer: `201` with the call's id, an `Idempotency-Key`, never repeated
  after a timeout) and `calls/{call_id}/pre-accept`, `accept`, `reject`,
  `terminate`; the call analytics are a ninth operation in the scope
  `analytics`, `GET /v1/wabas/{waba_id}/analytics/calls`. **A call is the
  number's, or it does not exist**: the service keeps its own records of the
  calls each number holds (a typed store on the bundle's `KvStore`,
  namespace `wa.server.call`, expiring 24 hours after a call's last event),
  written by the `calls` events and by the call placed, and read **before
  the tenant's token is opened**, so another tenant's call, another
  number's or an id no call has is `404` with zero vault reads and Meta not
  asked. A voicemail announcement's media is looked up as the number's own
  before the settings change. An SDP is in no log, error, audit event or
  `Debug`; a SIP server's password is never asked of Meta nor answered;
  recording and transcription are the caller's choice for each call, never
  a default, and the audit event says whether either was enabled. The new
  scope, namespace, operation ids and audit actions are pending the owner's
  confirmation before the first release. The OpenAPI document is additive
  only. No legal act and no consent decision in code.
  - Not offered (M5e2 routes the first two, the permission request message
    and the recording media; see that entry): the SIP password, a voicemail
    announcement upload with Meta's `use_case`.

### Added (roadmap M5l2)

- The service records its own thread actions in the inbox (design D390 to
  D393, the coordinator's decisions of 2026-11-07, swappable): after Meta answers a pass,
  a take or a release, `Routing` writes the owner (`another_app` with the
  target role, `this_app` with `escalation`, `idle`) to the bundle's
  conversation store, so a free-form reply after a pass is `409
  thread_owned_elsewhere` with no request to Meta and after a release goes on
  to Meta's window check. A refusal, a timeout or any failure records
  nothing. Library: `Inbox::conversation_of` (a `Recipient` led to the
  conversation `handover_key` leads a handover to, a BSUID along its
  changes), `Inbox::record_thread_owner_of` and `Inbox::record_release_of`
  (dated to the second, so a handover webhook of the same second or later
  wins). `Routing::new` takes the conversation store and the clock. OpenAPI
  unchanged. Names pending the owner's confirmation before the first release.
  `ThreadControl::pass`, `take` and `release` now read a 200 whose body says
  `"success": false` as an error (as every call that answers `success`
  does), so it is never recorded; a failed record is logged at `warn` on
  `meta_whatsapp_server::api::routing` by action and kind, never the user.

### Added (roadmap M5l)

- The service's conversation routing (`meta_whatsapp_server_core::routing`,
  `meta_whatsapp_server_api_axum::api::routing`; design D220 to D225, the
  coordinator's decisions of 2026-11-06, swappable): a new scope, `routing`, and four
  routes under `/v1/numbers/{pn}` over the library's `client::thread_control`:
  `GET …/routing-roles` (the roles the business holds and its standby grant)
  and `POST …/thread-control/pass`, `…/take` and `…/release`. The user is
  named by exactly one of `phone`, `wa_id` and `user_id` (a BSUID); a pass
  names one of Meta's six roles, never an app (no request field of the API
  names one); each action takes an `Idempotency-Key`, is never replayed after
  a timeout, and is an audit event (`thread_passed`, `thread_taken`,
  `thread_released`) holding neither the user nor the `metadata`, with Meta's
  texts withheld from its answer and logs. No call accepts terms. The caller's
  own actions are recorded in the inbox's thread owner state by M5l2.
  OpenAPI is additive (four operations, six schemas, the scope, the tag); a
  server skill, `meta-whatsapp-rs-server-routing`. Names pending the owner's
  confirmation before the first release.

### Added (roadmap M3e)

- The service's token-expiry event and metric (`meta_whatsapp_server_core::token_expiry`;
  OPEN_QUESTIONS #8, design D180 to D183, decided by the coordinator under the owner's delegation, swappable): a task of `serve` records
  `token_expiring` (`{event, waba_id, expires_at}`) in the outbox for the tenant
  holding a WABA whose stored token expires within `WA_SERVER_TOKEN_EXPIRY_LEAD`
  (7 days by default, or the outbox retention when that is shorter; `off` to turn it off; an explicit lead past the retention is refused at start), once per
  token and expiry, and counts it in `wa_server_token_expiry_events_total`. A new
  entry in `KnownEventType` (additive). The service's vault now reads the one clock
  the rest of the service reads.

### Renamed

The project is now **meta-whatsapp-rs** (the owner's decision of
2026-09-25), and so is the repository: `github.com/vaam-apps/meta-whatsapp-rs`
(the old `vaam-apps/wa-rs` URL redirects). The entries below this section
predate the rename and keep the names of their time.

| Before | After |
| --- | --- |
| crate `wa-rs`, `use wa_rs::…` | `meta-whatsapp-rs`, `use meta_whatsapp_rs::…` |
| `wa-core`, `wa_core` | `meta-whatsapp-core`, `meta_whatsapp_core` |
| `wa-client`, `wa_client` | `meta-whatsapp-client`, `meta_whatsapp_client` |
| `wa-webhooks`, `wa_webhooks` | `meta-whatsapp-webhooks`, `meta_whatsapp_webhooks` |
| `wa-adapters`, `wa_adapters` | `meta-whatsapp-adapters`, `meta_whatsapp_adapters` |
| `wa-typst`, `wa_typst` | `meta-whatsapp-typst`, `meta_whatsapp_typst` |
| `wa-server` (design only, no crate) | `meta-whatsapp-server` |
| consumer skills `wa-rs`, `wa-rs-*` | `meta-whatsapp-rs`, `meta-whatsapp-rs-*` (same suffixes) |
| skill stamp `Verified against wa-rs <sha> (<date>)` | `Verified against meta-whatsapp-rs <sha> (<date>)` |
| HTTP `User-Agent` `wa-rs/<version>` | `meta-whatsapp-rs/<version>` |
| test variables `WA_RS_REQUIRE_LIVE`, `WA_RS_TEST_POSTGRES_URL`, `WA_RS_TEST_REDIS_URL` | `META_WHATSAPP_RS_REQUIRE_LIVE`, `META_WHATSAPP_RS_TEST_POSTGRES_URL`, `META_WHATSAPP_RS_TEST_REDIS_URL` |

If you depend on the git repository:

- **`Cargo.toml`**: a revision from the rename on has no package named
  `wa-rs`. Rename the dependency and point it at the new URL:
  `meta-whatsapp-rs = { git = "https://github.com/vaam-apps/meta-whatsapp-rs", rev = "…" }`
  (the same for any `wa-*` crate you name directly, e.g. a `wa-core`
  dev-dependency). To keep your code unchanged for now, alias it instead:
  `wa-rs = { package = "meta-whatsapp-rs", git = "…", rev = "…" }`.
- **Code**: replace the paths as in the table (`wa_rs::` →
  `meta_whatsapp_rs::`, `wa_core::` → `meta_whatsapp_core::`, …, and
  `#[serde(with = "wa_core::…")]` strings). No public type, function or feature
  was renamed.
- **Skills**: remove the installed `wa-rs` and `wa-rs-*` skills
  (`npx skills remove <name> …`; `npx skills update` cannot refresh
  them, the repository has no skills by those names any more) and
  install the new ones with
  `npx skills add vaam-apps/meta-whatsapp-rs`; the old ones name crates
  and paths that no longer exist.
- **Stored data needs nothing**: every persistent identifier predates the
  rename and is unchanged (the vault's associated-data tags
  `wa-rs/token-vault/v1` and `wa-rs/token-vault/ledger/v1`, the OTP HMAC
  domains, the `wa.…` store namespaces, the Postgres `wa_` table prefix
  and the migration files, the Redis `wa:` prefix). docs/architecture.md
  § "Stable identifiers" lists them; tests fail if one changes.

For contributors: the test variables are renamed (table above). The
Compose project of `just test-live` is `meta-whatsapp-rs-test`, on the
same host ports as the old `wa-rs-test`: stop that one first
(`docker compose -p wa-rs-test down -v`), or starting the new one fails.
The dev container's Compose project is `meta-whatsapp-rs-dev`, so its
volumes (Claude config, shell history, cargo caches) start empty
(docs/dev-environment.md).

### Open questions closed

- #1 (crate names): decided by the owner on 2026-09-25, `meta-whatsapp-rs`,
  `meta-whatsapp-core`, `meta-whatsapp-client`, `meta-whatsapp-webhooks`,
  `meta-whatsapp-adapters` and `meta-whatsapp-typst` (see Renamed). The
  names were free on crates.io that day, but nothing is published: the
  workspace stays `publish = false` until a release is decided.
- #3 (Tech Provider or Solution Partner?): decided by the owner on
  2026-09-24, "support both, per deployment"; Solution Partner mode is
  below.
- #10 (resuming after a restart needed a placeholder code): decided on
  2026-09-26 under the owner's delegation, a code-less constructor;
  landed with roadmap L4 as `OnboardingRequest::for_resume` (see Added),
  and the entry is deleted from OPEN_QUESTIONS.md.
- #16 (a blank verify token failed only when a verification request
  arrived): decided on 2026-09-26 under the owner's delegation, an
  additive check beside the infallible builder; landed with roadmap L20d
  as `WebhookHandler::check` (see Added), and the entry is deleted from
  OPEN_QUESTIONS.md.
- #17 (coexistence echoes and history not recorded by the inbox):
  resolved in a3582b8; what that needs a port change for is #35 (below).
- #18 (Postgres and U+0000): decided by the owner on 2026-09-25, "store
  raw bytes". This reverts fd4667e's provisional replacement of U+0000
  with U+FFFD in `InboxSink` and `Inbox::send`: message content keeps it,
  and the Postgres store holds it (below, Changed).
- #20 (an id holding `/` was only percent-encoded, and whether Graph
  decodes `%2F` before routing is unverified): decided on 2026-09-26
  under the owner's delegation, each id checked against the shape Meta
  documents, opaque ids kept one encoded segment; landed with roadmap
  L20c (see Changed, breaking), and the entry is deleted from
  OPEN_QUESTIONS.md. What stays unverified for opaque ids is recorded
  in docs/architecture.md (rule 1 for every endpoint module).
- #22 (product-card carousel templates were created with 2–10 cards
  where Meta's page says to define two): decided on 2026-09-26 under the
  owner's delegation, exactly two at creation; landed with roadmap L20e
  (see Changed, breaking), and the entry is deleted from
  OPEN_QUESTIONS.md.
- #27 (open enums had five catch-all shapes, and a unit `Unknown`
  dropped Meta's value and wrote its own name back): decided on
  2026-09-26 under the owner's delegation, one shape, `Other(String)`,
  generated by one macro in meta-whatsapp-core; landed with roadmap L20a
  as `open_enum!` (see Changed, breaking), and the entry is deleted from
  OPEN_QUESTIONS.md.
- #31 (every SSE subscriber cloned every event): decided on 2026-09-26
  under the owner's delegation, broadcast `Arc<WebhookEvent>`; landed
  with roadmap L21b (see Changed, breaking), and the entry is deleted
  from OPEN_QUESTIONS.md.
- #34 (should `OtpConfig::namespace` be required?): decided yes by the
  maintainer, done in d67b3ac.
- #35 (synced coexistence history went through `append` like live
  messages): resolved by the `ConversationStore` port change below;
  decided by the owner on 2026-09-25, confirming the call the
  coordinating agent made (and told the maintainer of) on 2026-09-24.
- #36 (two types for one quality rating): decided by the owner on
  2026-09-25, keep both. `wa_client::common::QualityRating` and
  `wa_webhooks::fields::templates::TemplateQualityScore` document the
  mapping (by wire value; `NA` is `NotApplicable` on the client's side and
  `Other("NA")` on the webhook's; the client matches case-insensitively,
  the webhook exactly), and so does the `wa-rs-webhook-events` skill,
  whose example converts one into the other.
- #37 (should a revoke also match its conversation?): decided by the
  owner on 2026-09-25, no: a revoke matches the business number and the
  direction, whatever conversation key it arrived with. The port and the
  conformance suite state it, and a new conformance case pins it.
- #38 (a revoked message keeps its content): decided by the owner on
  2026-09-25, it keeps its text and payload, for the merchant's records;
  documented as the port's behaviour.
- #39 (when to revoke the credit line after `PARTNER_REMOVED`; server
  D14): decided by the owner on 2026-09-25, at once on every
  `PARTNER_REMOVED` of your solution, coexistence removals with
  `disconnection_info` included. The library stays passive (the
  integrator's handler calls `revoke_credit_line`); the
  `wa-rs-embedded-signup` example does so, and a merchant who reconnects
  is funded again only through `OnboardingRequest::reshare_after_revocation`,
  which the example gates behind a one-time reconnect grant (see Changed).
- #40 (`onboard_with_approval` required in Solution Partner mode):
  decided by the owner on 2026-09-25, it stays required.
- #41 (clearing a share whose answer was lost): decided by the owner on
  2026-09-25, an explicit operator call:
  `EmbeddedSignup::clear_pending_share` (below).
- #42 (marking a business revoked when nothing was ever shared): decided
  by the owner on 2026-09-25, `offboard` keeps marking it; onboarding that
  business later in Solution Partner mode needs
  `OnboardingRequest::reshare_after_revocation`.

### Open questions decided

On 2026-09-26, under the owner's delegation (AGENTS.md § Decisions): the
coordinator decided every entry whose choice ships swappable, and the
code decides nothing legal (a legal act is an explicit, audited operator
action; performing it is the deployer's). Each entry in
[OPEN_QUESTIONS.md](OPEN_QUESTIONS.md) says how to swap its choice and
names its roadmap item; "no code" means none is needed. Still open: #33
(message ids unique per store or per number: a primary-key migration of
stored data, the owner's).

- Naming: #2, `meta_whatsapp_rs::client` stays both the module and the
  shortcut (no code).
- Embedded Signup:
  - #4, the two-step PIN is typed per attempt, never generated or
    stored (design D6; no code);
  - #5, one WABA per signup by default, every granted WABA as an opt-in
    (L11b, landed: `EmbeddedSignup::onboard_wabas`, see Added);
  - #6, no tenant policy in the library: `onboard_with_approval` stays
    the hook, the service refuses a WABA another tenant holds (D4; no
    code);
  - #7, the coexistence sync runs inside onboarding by default, an
    option turns it off (L11d);
  - #8, no refresh: the expiry is surfaced before it lapses (L11e,
    landed: `TokenVault::token_expiry`, see Added; M3e);
  - #9, key custody stays the integrator's, rotation on demand, the
    cadence documented (M3a);
  - #10, a code-less `OnboardingRequest` for `resume`, additive (L4,
    landed with one breaking type change, the field `code` now an
    `Option`: see Added and "Open questions closed");
  - #11, hosted Embedded Signup integrated beside the code flow (L11a);
  - #12, the worked example's pre-fill shape kept, checked in Meta's
    Integration Helper (L25).
- OTP: #13, the issue limit, cooldown and attempts kept (no code); #14,
  the pepper stays the integrator's, with no rotation (no code).
- Webhooks: #15, the 60 s dedup lease kept (no code); #16, an additive
  check for a blank verify token (L20d, landed: see Added and "Open
  questions closed").
- Storage: #19, `rediss://` with an explicit aws-lc-rs provider, never
  the process default (L21c, landed: see Added).
- Security: #20, ids checked against their documented shape, opaque ids
  still one encoded segment (L20c, landed: see Changed and "Open
  questions closed"); #21, the scoped quick-xml ignore
  kept until typst upgrades (no other code).
- Product details:
  - #22, product-card carousel templates created with exactly two cards
    (L20e, landed: see Changed and "Open questions closed");
  - #23, `add_participants` kept, with its warning (no code);
  - #24, `set_button_click_tracking` stays in analytics (no code);
  - #25, rendering keeps failing until `with_today` is set (no code);
  - #26, accepting the In-App Signup terms: an explicit, audited operator
    action, the deployer's act (M5i);
  - #45 (new), the max-price beta agreement: an explicit call in the
    library, an audited operator action in the service, the deployer's
    act (L13, M5h).
- API conventions: #27, one catch-all shape, `Other(String)`, from one
  macro in core (L20a, breaking; landed: see Changed and "Open questions
  closed"); #28, `#[non_exhaustive]` on response
  and webhook types and open enums (L20b, breaking; landed: see
  Changed); #29, the axum and
  sqlx re-exports kept (no code).
- Webhooks and live updates: #30, a permanently failing event is
  dead-lettered, the rest of the batch delivered (L21a); #31, live
  events shared as `Arc<WebhookEvent>` (L21b, breaking; landed: see
  Changed and "Open questions closed").
- CMS inbox: #32, the calls that reopen the window recorded as window
  events (L5, L7); #44, standby messages as window events and thread
  ownership tracked, each with an explicit override (L5, L7, M2d),
  amended on 2026-09-27: after a handover to this app, the window check
  lets Meta decide (`ReplyChecks::trust_handover`, L7).
- Service: #43, media ids the service recorded as received exempted from
  the `phone_number_id` check (M2e; landed, see Added; the live check
  against Meta is still to run, so the entry stays).

### Added

- **Service: hosted signup, several WABAs in one signup and pre-verified
  numbers** (roadmap M3f, parity rows 121 to 123 done in the service;
  choices D200 to D205, decided 2026-11-06; from Meta's
  `embedded-signup/hosted-es` and `embedded-signup/pre-verified-numbers`
  pages, read on 2026-11-06). `POST /v1/admin/signup/hosted` (admin key)
  claims a `PARTNER_ADDED` the service remembered (`WA_HOSTED_SIGNUP`) for
  the tenant the operator names and runs the library's hosted onboarding
  (an operator's action, not a tenant's: the ids a claim names are no
  secrets, so a tenant route would let one tenant take another's
  merchant, D202); `POST /v1/signup/complete` binds every
  granted WABA with `WA_SIGNUP_EVERY_GRANTED_WABA=on` (each under the
  ownership rules: a WABA another tenant holds is `409
  waba_owned_by_another_tenant`, never taken) and, off, binds the primary
  WABA and lists the others in `not_bound_waba_ids`; the pool of
  pre-verified numbers has admin routes (`/v1/admin/pre-verified-numbers`)
  and a per-tenant reservation its launch (`pre_verified_phone_ids`)
  checks. New settings `WA_SIGNUP_EVERY_GRANTED_WABA`, `WA_HOSTED_SIGNUP`,
  `WA_SYSTEM_TOKEN`, `WA_PARTNER_BUSINESS_ID`, stored names `wa.es.hosted`
  and `wa.es.preverified`, the hosted claim's route and the audit actions,
  all pending the owner's confirmation before the first release.
  The OpenAPI document grew by six paths and two optional answer fields,
  additively. No legal act is taken.

- **Service: commerce, QR codes, analytics and the block list** (roadmap
  M5g, parity rows 71, 102, 103, 106 and 107). Four key scopes (`commerce`,
  `qr_codes`, `analytics`, `contacts`; names pending the owner's
  confirmation) and 17 routes: a number's commerce settings, the catalog
  its WABA connects with its products (a catalog found in the WABA's own
  list first), QR codes (a code found in the number's own list first), the
  messaging, conversation, pricing and template analytics (ranges bounded
  by Meta's look-back, half hours by the service), and the block list
  (blocks and unblocks audited by count, never by person; Meta's texts in
  no answer and no log). The OpenAPI document grew by 12 paths, additively.


- **Groups, in the service** (roadmap M5f, parity rows 77, 79 and 81 now
  done in the service and row 76 partial until the picture, M5f2; choices
  D150-D156, decided by the coordinator 2026-11-05, swappable; from Meta's
  `groups/reference`, `groups/webhooks` and `analytics` pages, read on
  2026-11-05). A new scope, `groups`, and thirteen operations under
  `/v1/numbers/{pn}/groups`: create (`202` with Meta's `request_id`; an
  `Idempotency-Key`), list, read, change the subject and description,
  delete, the invite link (read, reset), the participants (list, remove),
  the join requests (list, approve, reject) and the group's analytics.
  **A group is the number's, or it does not exist**: the service keeps its
  own records of the groups each number holds (a typed store on the
  bundle's `KvStore`, namespace `wa.server.group`), written by Meta's
  `group_lifecycle_update` events and by the listing, and read **before the
  tenant's token is opened**, so another tenant's group, another number's
  or an id no group has is `404` with zero vault reads and Meta not asked.
  Nothing of a participant reaches a log, an error or an audit event: the
  changes are audited by count and outcome, and a failed call answers
  Meta's code and the service's kind, never Meta's text. The new scope, the
  namespace, the operation ids and the audit actions are pending the
  owner's confirmation before the first release. The OpenAPI document is
  additive only.
  - Not offered: the group's picture (M5f2), pinning (a send), adding
    participants (Meta: they join through the invite link), deleting the
    invite link, leaving (Meta documents no call).
  - Gap, in the library: its debug line for a Graph request names the path
    it calls, so a group's id (which embeds the business number) is in that
    one line at `debug` (the groups' error codes were a second gap, closed
    by the next entry).
- **Group error codes** (roadmap L27, design D170-D172, decided by the
  coordinator on 2026-11-05 under the owner's delegation, swappable; from Meta's `groups/error-codes` page and
  `groups/reference`, read on 2026-11-05). `ErrorKind::from_code`
  classifies `131020`, `131041`, `131059`, `131201`-`131215` (existing
  kinds where one fits, nine new ones: `invalid_cursor`,
  `group_participant_not_found`, `join_request_not_found`,
  `group_limit_reached`, `group_creation_disabled`,
  `group_partially_applied`, `recipient_terms_not_accepted`,
  `group_suspended`, `group_rate_limited`). None is retryable, and none
  is resent automatically. The service answers each new kind's code
  (`422`, `409`, `403`, `429`) with Meta's code and none of its text; the
  OpenAPI document gains the nine codes and nothing else. The nine names
  are pending the owner's confirmation before the first release. The
  classification is the library's, whatever endpoint answered: see
  Changed, for the three codes a send or a media call may also see.
- **Calling error codes** (roadmap L28, design D240-D243, the
  coordinator's decision under the owner's delegation, swappable; from Meta's `calling/troubleshooting`
  page, read on 2026-11-06). `ErrorKind::from_code` classifies `138000` to
  `138007`, `138009`, `138012` to `138015` and `138017` to `138023`
  (existing kinds where one fits: `138001` `undeliverable`, `138013`
  `feature_not_available`; eight new ones: `calling_not_enabled`,
  `calling_temporarily_disabled`, `call_permission_missing`,
  `call_permission_already_granted`, `call_already_ongoing`,
  `call_limit_reached`, `call_connection_failed`, `call_media_timeout`).
  None of the eight is retryable, and none is resent automatically (a
  call that may have connected is never replayed). The service answers
  `409` (`calling_not_enabled`, `call_permission_missing`,
  `call_permission_already_granted`, `call_already_ongoing`), `403`
  (`calling_temporarily_disabled`), `429` (`call_limit_reached`) or `502`
  (`call_connection_failed`, `call_media_timeout`) with Meta's code and
  none of its text, where it answered `502 unknown`; the OpenAPI
  document gains the eight codes and the routes' status descriptions,
  nothing else. The eight names are pending the owner's confirmation
  before the first release. `131055` (a Graph call to a SIP number) stays
  the messages page's `marketing_not_allowed`: a code cannot tell them
  apart. The classification is the library's, whatever endpoint answered:
  see Changed.
- **Resumable media uploads and conversion on upload, in the service**
  (roadmap M5c1, parity rows 47 and 48 now done in the service; choices
  D125-D131, proposed, pending the coordinator's decision; from the
  Graph API's Resumable Upload guide, which Meta documents outside the
  WhatsApp pages, and the media table of `business-phone-numbers/media`).
  - `POST /v1/numbers/{pn}/media-uploads` (the file's name, length and
    type, with an optional `Idempotency-Key`), `POST
    /v1/numbers/{pn}/media-uploads/{upload_id}?file_offset=N` (a raw
    chunk) and `GET /v1/numbers/{pn}/media-uploads/{upload_id}`, scope
    `media`, over the library's three calls. The id is the service's own,
    over a record on the `KvStore` (namespace `wa.server.upload`, 24
    hours); another tenant's or another number's upload is `404` with
    nothing asked of Meta. The `handle` is answered by the chunk that
    completes the file and by the status after it: a template's
    `header_handle`, and M5c2's profile picture. Meta states no chunk
    size, total size or lifetime: the bounds are the media table's limits
    per kind, `WA_SERVER_MEDIA_MAX_BYTES` and the declared length.
  - `convert` on `POST /v1/numbers/{pn}/media` (`ogg_opus`,
    `static_sticker`, `animated_sticker`, `jpeg`, `png`) with
    `WA_SERVER_MEDIA_CONVERTER=ffmpeg` (and
    `WA_SERVER_MEDIA_CONVERTER_PROGRAM`), in a build with the server
    crate's new feature `ffmpeg`: the converted bytes are uploaded, under
    the library's converter guards and a 20 s limit. Without a converter
    nothing changes. New error codes `resumable_upload_not_configured`
    (409) and `media_conversion_failed` (502); `WA_APP_ID` also opens
    upload sessions. `Settings` gains `media_converter` and `app_id`.
  - The OpenAPI document is additive: three operations, and `type` of the
    upload form no longer required (a form with `convert` has none).
    New names, pending the owner's confirmation before the first
    release: the namespace, the operation ids, the codes, the path, the
    field and its values, the settings and the feature (design D125-D131).
- **Profile picture and display name, in the service** (roadmap M5c2,
  parity rows 64 and 65 now done in the service; choices D160-D166,
  proposed, pending the coordinator's decision; from `business-profiles`,
  `reference/whatsapp-business-phone-number/whatsapp-business-profile-api`
  and `display-names`).
  - `PATCH /v1/numbers/{pn}/profile` takes `profile_picture_upload_id`:
    one of the number's own completed JPEG or PNG uploads (M5c1), whose
    handle the service reads from its record and sends as
    `profile_picture_handle`. Another tenant's or another number's upload
    is `404` with nothing asked of Meta; a raw handle is not accepted.
    `GET` and `PATCH` answer `profile_picture_url` too.
  - `POST /v1/numbers/{pn}/display-name` asks Meta to review a new
    display name (`202`, an optional `Idempotency-Key`, audited by count
    and outcome as `display_name_change_requested`, never the name) and
    `GET` reads `verified_name`, `name_status`, `new_display_name` and
    `new_name_status`. The name applies only once Meta approves it and the
    number is registered again (the existing route, with its PIN).
  - What customers read is refused before any request when it spoofs or
    is unsafe (D165): a display name with a bidi override, a zero-width
    character or another invisible format character (the joiners and
    direction marks scripts need are kept), and in the profile an
    `about`, `address` or `description` with a control or such a
    character, an `email` without the shape `name@host` and a website
    that is not an `http` or `https` URL without credentials (`422` on
    the field).
  - The OpenAPI document is additive (two operations, two fields). Scope
    `numbers`; no new scope, code, setting or stored name. New names,
    pending the owner's confirmation before the first release: the
    operation ids, the path, the field and the audit action.
- **Number settings, in the service** (roadmap M5c3, parity rows 66,
  109, 129–131 and 151 now done in the service, 128, 132, 133 and 156
  partly; choices D190-D193, decided by the coordinator on 2026-11-06 under the owner's delegation;
  from `settings-api`, `business-scoped-user-ids`,
  `official-business-accounts`, `business-compliance-information-api`,
  `support/health-status` and `conversational-components`).
  - `GET /v1/numbers/{pn}` reports `messaging_limit_tier`.
  - `GET` and `PATCH /v1/numbers/{pn}/settings` (one setting per call),
    `PUT` and `DELETE …/settings/payload-encryption` (the business's key
    in the body only, in no log, error or answer; Meta's `cloud_encryption_key`
    is not answered), the username and its suggestions, the Official
    Business Account status and application, compliance information,
    health status, conversational components and `DELETE
    …/contact-book/{bsuid}`.
  - The compliance declaration is the one legal act: `403
    feature_not_available` until the deployment sets
    `WA_SERVER_LEGAL_ACTS=on`, then audited; the application and the
    contact book erasure are audited, not gated (D192).
  - The OpenAPI document is additive (sixteen operations, one field).
    New names, pending the owner's confirmation before the first release:
    the setting, the operation ids, the paths and the audit actions.
- **CrateStack enters the workspace** (roadmap S10, design D20 and §8.3;
  coverage row 33; no parity or category row changes status: the
  adapter serves nothing yet).
  - `deny.toml`: BlueOak-1.0.0 allowed for `minicbor` and
    `minicbor-serde` only, as two `[[licenses.exceptions]]` entries, not
    in `allow` (D20 (a), the owner's yes of 2026-11-02). `just deny`
    passes, and fails on those two crates when the entries are removed;
    the adapter's `tests/licence_scope.rs` fails when the licence is
    widened (into `allow`, to a third crate, or beside another licence),
    which `just deny` would pass.
  - The workspace manifest: `cratestack-api` 0.17 (`~0.17.2`, under the
    key `cratestack`, no default features but `codec-json`), CrateStack's
    facade for `db = None` schemas, which brings no sqlx.
  - A new crate, `meta-whatsapp-server-api-cratestack`: `schema/api.cstack`
    (procedures only) with one procedure, `version`
    (`POST /$procs/version`, no key, JSON only, a 1 KiB body bound),
    answering `GET /v1/version`'s four fields; `router(ApiVersion)` and
    `SCHEMA`.
  - `meta-whatsapp-server`: the feature `api-cratestack` (not a default)
    compiles the adapter in and re-exports it as `api_cratestack`; the
    internal listener still serves `api-axum` alone, and
    `openapi/v1.json` is unchanged. `tls::install_default_provider`
    installs aws-lc-rs as rustls' process-default crypto provider unless
    one is installed, and `cli::run_with` calls it before every command
    (D20 (b)): with CrateStack, rustls has both providers compiled in
    (`ring` through CrateStack's HTTP client), and `ClientConfig::builder()`
    would panic. `tests/tls.rs` proves the panic before start-up and the
    build after it, and Postgres with `sslmode=require` in the same
    binary (live). sqlx builds its `sslmode=verify-ca` verifier from the
    process default, so without the install that mode panics in such a
    build: `tests/tls_verify_ca.rs` (live) proves the panic and the
    verified, encrypted connection after the install. The `serve::serve*`
    functions and `serve::connect` say in their rustdoc to call the
    install first when the command line does not.
  - The deploy image's build context leaves out `.test-tls/`, the
    test-only TLS material (`deploy/compose/Dockerfile.dockerignore`).
  - The test Postgres (`compose.test.yaml`, the devcontainer) speaks
    TLS on the test-only certificate of `tools/test-tls/generate.sh`.
  - Pending the owner's confirmation before the first release: the
    feature `api-cratestack`, the crate's name, and the procedure's wire
    name and fields.

- **Webhooks out** (roadmap M2c, acceptance test M2.4; parity row 10 now
  done in the service; categories 19 and 39; coverage row 33; design
  §4.4's *as built*; D105–D113, decided by the coordinator under the
  owner's delegation).
  - **Routes** (scope `webhooks`, additive in `openapi/v1.json`): `POST`
    and `GET /v1/webhook-endpoints`, `GET`, `PATCH` and `DELETE
    /v1/webhook-endpoints/{id}`, `POST …/{id}/rotate-secret`, `POST
    …/{id}/test` (a ping, `202`), `GET …/{id}/deliveries`, `POST
    …/{id}/deliveries/{delivery_id}/retry` (`202`). New codes: `409
    webhooks_not_configured` (no `WA_SERVER_DATA_KEY`) and `409
    webhook_endpoint_limit_reached` (10 a tenant).
  - **Deliveries**: Standard Webhooks (`webhook-id` the event's id,
    `webhook-timestamp`, `webhook-signature` `v1,…`, two during a 24 h
    rotation), the envelope `GET /v1/events/{id}` answers, `data` left
    out past 256 KiB (`truncated: true`); at least once, retried 10 s
    doubling to an hour with jitter for 72 h
    (`WA_SERVER_WEBHOOK_RETRY_WINDOW`), then `failed`, an endpoint failing
    the whole window disabled; one replica per delivery (a claim under a
    lease, `WA_SERVER_WEBHOOK_LEASE`), bounded per endpoint, tenant and
    replica (`WA_SERVER_WEBHOOK_IN_FLIGHT`, `…_PER_TENANT`,
    `…_PER_ENDPOINT`).
  - **Destinations**: `WA_SERVER_WEBHOOK_ALLOWED_DESTINATIONS` (names,
    `*.` names, CIDRs), `https` outside development, every resolved
    address checked at creation and again at every attempt, the checked
    address the one connected to, non-public addresses only inside a
    listed CIDR (every IPv6 address outside `2000::/3` among them),
    metadata addresses never; no redirect followed, the answer's head
    within 16 KiB and 1 KiB of its body read, 10 s, the connection closed
    when the time limit cuts the attempt.
  - **Secrets**: `whsec_` and 32 random bytes, shown once, sealed under
    `WA_SERVER_DATA_KEY` (`WA_SERVER_DATA_KEY_ID`,
    `WA_SERVER_DATA_PREVIOUS_KEYS`); a throwaway key on memory storage.
  - **Storage**: Postgres migration 9, `webhooks out` (numbered after
    M2f's 8), `wa_server_webhook_endpoints` and
    `wa_server_webhook_deliveries`; every name pending the owner's
    confirmation (docs/architecture.md § Stable identifiers).
- **WhatsApp Flows in the service** (roadmap M5d, parity rows 61 and 62
  now partial in the service, the rest in M5d2; choices D132–D136,
  decided by the coordinator on 2026-11-05 after an adversarial review;
  from Meta's
  `flows/guides/flowsapi`, `lifecycle`, `implementingyourflowendpoint`,
  `healthmonitoring` and `whatsapp-business-encryption` pages, read on
  2026-11-05). **Management**: a new scope, `flows` (one scope per family: a key
  that edits templates does not manage Flows), on a WABA of the
  tenant, each route the library's call: `POST` and `GET
  /v1/wabas/{waba_id}/flows`, `GET`, `PATCH`, `DELETE
  …/flows/{flow_id}`, `PUT …/flows/{flow_id}/json` (the Flow JSON as the
  body, at most 2 MiB, uploaded byte for byte; Meta's validation errors
  are the answer), `POST …/preview`, `…/publish`, `…/deprecate`. The
  design's M5.2: a Flow id is read first (`GET /{flow_id}`) and acted on
  only when Meta names the path's WABA as its owner (a creation's
  `clone_flow_id` too), else `404` with nothing acted on and that read
  the only request (D135); a creation takes an `Idempotency-Key`; the
  changes are audited (`flow_updated`, `flow_json_uploaded`,
  `flow_published`, `flow_deprecated`, `flow_deleted`). The OpenAPI
  document is additive only (6 paths, 10 schemas, the `flows` tag, `flows`
  in `Scope`). A Flow's `endpoint_uri` may not be this service's address
  for another WABA (`422`): the signature binds the app, not the path.
  **The data endpoint**: `POST /webhooks/flows/{waba_id}` on the public
  listener, no API key: Meta's `X-Hub-Signature-256` checked in constant
  time against every app secret before any record is read, key loaded or
  byte parsed (`432`), the WABA's tenant (`404`), decryption with the
  deployment's Flow private key (new setting `WA_SERVER_FLOWS_PRIVATE_KEY`,
  an unencrypted 2048-bit RSA key in PEM; unset, the route is `404`; every
  failure `421`), the health check and the error notification answered
  by the service, a data exchange by the integrating app through the new
  port `FlowHandler` (the binary plugs in none: `503`), the answer sealed
  with the flipped IV; 256 KiB, 32 at once, 5 s for the app; the metric
  `wa_server_flow_endpoint_requests_total`. Nothing of a request's data,
  its token, the Flow JSON, the preview link or the key is logged
  (`tests/common/capture.rs`). Tested with requests and answers made by
  Meta's own Node.js sample code (`tests/flows_data/kat_endpoint.mjs`),
  byte for byte. Not done: the app over HTTP, a key per tenant, the
  number's business public key, the Flow's assets, `health_status` and
  `application_id` (M5d2); the replay guard on a request's IV (Meta states
  no validity window for a request: design D136). The new setting, scope
  name, route, metric, operation ids and audit actions are pending the
  owner's confirmation before the first release.
- **A template's life after its creation, in the service** (roadmap
  M5b, parity rows 95, 96, 101 and 153 now done in the service, rows 99
  and 100 verified through it; choices D115–D122, proposed, pending the
  coordinator's decision; from Meta's template management, library,
  migration, comparison, pausing, archival and groups pages, and the
  marketing, utility and catalog template pages, read on 2026-11-02).
  Scope `templates`, on a WABA of the tenant, each route the library's
  call: `PATCH /v1/wabas/{waba_id}/templates/{id}` (an edit, Meta's
  body), `POST …/templates/{id}/unpause`, `GET …/templates/{id}/compare`,
  `POST …/templates/archive` and `…/unarchive` (`hsm_ids`), `GET` and
  `POST …/templates/library` (the Template Library browsed, and a
  template created from an entry), `POST …/templates/migrations` (from
  another of the tenant's WABAs), and template groups (`POST
  /v1/wabas/{waba_id}/template-groups`, `GET`, `PATCH`, `DELETE
  …/template-groups/{group_id}`). The design's M5.2 for this family:
  every template id a request names is the WABA's before anything acts
  on it (one by its name, as a get; a list in one walk of the WABA's
  templates, at most 10 pages of 100, D116), a migration's source is a
  WABA of the caller's own tenant (D117), a group is read first and acted
  on only when Meta names the path's WABA as its owner (D118); else
  `404 not_found` with nothing done. Bodies are Meta's JSON with no key
  dropped, a `zero_tap_terms_accepted: true` refused wherever it is. A
  creation from the library, a migration and a group's creation take an
  `Idempotency-Key` (D119); the changes are audited (D120). The OpenAPI
  document is additive only (12 operations, 20 schemas; one tag's
  description reworded). Every kind of parity row 99 (coupon,
  limited-time offer, media-card and product-card carousels, location,
  call permission request, catalog, MPM, SPM and the product header) is
  created through the service from Meta's example with no key dropped,
  and row 100's TTL and tap target reach Meta through it
  (`tests/template_lifecycle.rs`). A template send naming a `catalog_id`
  (a single-product header, a product card) is sent only when that
  catalog is the number's WABA's, as a product message's is (D122; M5a
  left it to M5b).
- **The send union's other types in the service** (roadmap M5a, parity
  rows 22, 29, 37, 51, 53, 56, 57, 59, 60 and 104, now done in the
  service too; categories 2, 4, 10, 11, 14 and 24, coverage row 33;
  choices D100–D104, decided by the coordinator under the owner's
  delegation; from Meta's Direct Send,
  media and product carousel, catalog, calling, Flows, groups, location
  request, address and business-scoped user id pages, read on
  2026-11-02). `POST /v1/numbers/{pn}/messages` and the inbox reply
  (`POST /v1/numbers/{pn}/conversations/{contact}/messages`) take `pin`
  (to a group), the `interactive` types `location_request_message`,
  `request_contact_info`, `call_permission_request`, `voice_call`,
  `flow`, `address_message`, `carousel` (media cards or product cards),
  `product`, `product_list` and `catalog_message`, and Direct Send's
  `category` (`utility`, `authentication`, `service`), `ttl_seconds` and
  `direct_send_config` on any type. Each is read into the library's own
  type and checked by its rules before any request; what the request
  carries is compared with what the library would send, so a key it
  would drop (a footer on a carousel, a misspelt Flow parameter, a
  card's media by `id`) is `422 invalid_request` on its path, nothing
  sent. A Flow named by `flow_id` and a product message's `catalog_id`
  are checked to be the number's WABA's with the number's token (`GET
  /{flow_id}`, `GET /{waba_id}/product_catalogs`): another WABA's, or an
  id Meta refuses, is `404 not_found` and nothing is sent. A Flow's
  `flow_token` reaches no log. On the inbox reply every new type is
  free-form (refused outside the 24-hour window with nothing asked of
  Meta, the Flow's and the catalog's checks included), but a Direct Send
  `utility` or `authentication` reply, which Meta sends as a template,
  is not. The OpenAPI document is additive only: `type` gains `pin`,
  `interactive.type` ten values, `action.parameters` four `anyOf`
  alternatives and `action.sections` a product section, `action` gains
  `cards`, `catalog_id` and `product_retailer_id`, the send and reply
  bodies `pin`, `category`, `ttl_seconds` and `direct_send_config`, and
  `interactive.body` is no longer required (a call permission request
  and a single product may have none; every other type still requires
  it). No new route, error code, setting or stored name.

- **The reviewed event types and the service's number events** (roadmap
  M2d, design D25, acceptance test M2.6; parity row 84 now done in the
  service, rows 137 and 139 waiting only for M5h and M5l; categories 16,
  18 and 19; coverage rows 29 and 33).
  - **Tenant-visible** (`meta_whatsapp_server_core::events`):
    `standby_observed`, `thread_control_changed` and
    `user_action_reported` move from `OPERATOR_EVENT_TYPES` (3 types
    left: `unknown`, `unparsed`, `partner_solution_updated`) to
    `TENANT_EVENT_TYPES` (34), so `GET /v1/events`, `GET /v1/events/{id}`,
    both streams and the `types` filter carry them, for their number's
    tenant only, routed as every event naming a number (the binding
    epoch and D36's rules unchanged). The OpenAPI document is additive
    only: six values appended to `KnownEventType` (the one line removed
    is a comma). No event data snapshot changed and none was added (every
    fixture of the three types was pinned already).
  - **The service's number events** (`meta_whatsapp_server_core::number_events`,
    new): `number_connected` (an admin attach, once the token is stored,
    or an Embedded Signup completed or resumed), `number_disconnected`
    (`reason`: `tenant_disconnected`, `operator_unbound`, or, for Meta's
    `account_update` offboarding, `partner_app_uninstalled` and
    `account_deleted`; recorded before the binding goes, and for
    `account_update` before anything is revoked or deleted) and
    `number_reconnect_required` (a `190` marking a number anew), one per
    number, `data` `{event, phone_number_id, waba_id[, reason]}`, keyed by
    the binding's epoch (once per binding generation), guarded by the
    outbox's own `RouteGuard` (the number under the epoch's WABA, dated
    the second after that binding began), and waking the tenant's
    streams. `NumberEvents`, `NumberEvent`, `DisconnectReason`,
    `NUMBER_EVENT_TYPES`; `Inbound::number_events`;
    `Authorizer::with_number_events` (the server's `AppState` sets it;
    without it none is recorded). The attach, the tenant's disconnect and
    the admin unbind answer `503` when the outbox fails to record them.
  - **Conformance**: `conformance::webhooks::REVIEWED_EXAMPLES` (Meta's 11
    examples of the three types, the library's fixtures), `example_on`,
    `the_reviewed_types_reach_their_numbers_tenant_and_no_other`,
    `the_reviewed_types_of_a_previous_holder_reach_no_tenant`;
    `conformance::live::the_reviewed_types_reach_their_numbers_tenants_streams_only`;
    the new suite `conformance::number_events` (in `conformance::run`).
  - **Decided by the coordinator on 2026-11-02, under the owner's
    delegation, swappable** (design §10): D80 (the number events'
    `data`), D81 (when each is recorded), D82 (their guard and date),
    D83 (their outbox key, label `meta-whatsapp-server/number-event/v1`),
    D84 (listed in `TENANT_EVENT_TYPES`), D85 (`user_action_reported`'s
    `data` served whole). The three type names, the four `reason` values
    and the label are new stored names, pending the owner's confirmation
    before the first release.
  - **Review fixes**: an Embedded Signup's completion or resume records
    `number_connected` before it drops a kept attempt (an outbox failure
    is `503` with the attempt kept, and the resume records them; before,
    the resume found nothing to resume), and Meta's `account_update`
    offboarding records `number_disconnected` once Graph confirmed,
    before anything is revoked or deleted (before, an outbox failure
    left the token deleted and the binding kept). `ACCOUNT_DELETED`'s
    offboarding is tested over HTTP for the first time.

- **`EmbeddedSignup::offboard_if_unchanged`** (roadmap M3a's review):
  `offboard`'s revocation, then the token deleted only if its vault
  record is still the one read (`TokenVault::get_versioned`, then
  `delete_if_unchanged`), so a token stored while the revocation's calls
  ran is kept (`Offboarded::token_deleted` is `false`). For a caller whose
  records may move the WABA to another holder meanwhile: the service's
  partner disconnections use it. `offboard` is unchanged.

- **India's checkout button templates and the third party validation**
  (roadmap P1d, parity row 141, now done in the library; category 15,
  coverage row 32; from `payments/payments-in/checkout-button-templates`,
  `payments/payments-in/onboarding-apis` and `payments/payments-in/pg`,
  read on 2026-11-02).
  - **Templates** (`meta_whatsapp_client::templates`): `Button::checkout()`
    and `Button::CHECKOUT_LABEL` (`Buy now`). An `ORDER_DETAILS` button
    so labelled is checked as a checkout button: a `MARKETING` template
    with an `IMAGE` or `VIDEO` header (required), one checkout button and
    up to 9 quick replies, or the first button of each card of a media
    card carousel. Sent with `TemplateMessage::order_details_button`,
    whose order may carry `payments::ShippingInfo` (`ShippingAddress`,
    every limit of the page) in INR for physical goods; each order
    details button of a message has its own `reference_id`.
  - **The checkout endpoint** (`meta_whatsapp_client::payments::checkout`,
    feature `flows-endpoint`): `FlowEndpointKey::decrypt_checkout_request`
    (the Flows endpoint's crypto, `decrypt_request` made generic inside
    the crate, not re-implemented), `CheckoutRequest` (`CheckoutSubAction`:
    `get_coupons`, `apply_coupon`, `remove_coupon`, `apply_shipping`;
    `CheckoutInput` with the buyer's `user_id`, `SelectedCoupon` and
    selected address) and `CheckoutResponse` (`Coupon`s, or the repriced
    order), whose `validate` checks India's rules, no payment settings,
    the total equal to `subtotal + tax + shipping - discount - coupon
    discount`, a coupon after `apply_coupon` and none after
    `remove_coupon`. `OrderDetailsParameters` gains `shipping_info`,
    `coupon` (`AppliedCoupon`), and `coupon()`, `without_coupon()`,
    `expected_total()`, `with_expected_total()`.
  - **The data endpoint's link**: `PaymentConfigurations::link_data_endpoint`
    (`POST /{WABA_ID}/payment_configuration/{CONFIGURATION_NAME}`,
    `data_endpoint_url`, an absolute URL spelt `https://` then a host,
    without user info (an empty `@` included), fragment or backslash,
    sent as given, any host accepted (a private address too: only the
    deployment knows); replayed: it sets a value; the answer is
    undocumented, so only `"success": false` fails).
  - **Third party validation** (alpha): `PaymentSetting::third_party_validation`
    (`ThirdPartyValidation`, `TpvGateway::Razorpay` or `Payu`), its
    `EncryptedPaymentGatewayData` never shown by `Debug`; INR only. The
    gateway's encryption is the caller's.
  - Every example of the three pages is an exact-JSON test; each
    endpoint sample request is encrypted as the WhatsApp client does,
    decrypted, answered with the typed sample response, sealed, and
    opened again to the page's JSON. Not wrapped, being undocumented:
    unlinking the data endpoint, a shipping address's floor number, a
    health check or error answer at the checkout endpoint.

- **Erasure in the service** (roadmap M2f, parity row 91: the service's
  part done but the bot's auto-delete over HTTP, M5k; choices D86–D91,
  decided by the coordinator under the owner's delegation, D89 and D90
  narrow by default). `POST /v1/numbers/{pn}/erasures`
  (`erase_customer`, a new scope `erasure` that no other scope grants)
  erases a person on one of the tenant's numbers, only when called:
  `{confirm: <pn>, contacts: [1..16]}`, the identities closed over the
  inbox's (`Inbox::identities`), then a journal entry (the hex
  HMAC-SHA256 of `<phone_number_id>|<contact>` under the new secret
  `WA_SERVER_ERASURE_KEY`, written before anything is deleted, by
  default the log target `erasure_journal`), the tenant's own outbox rows
  naming them (never the number's operator-only rows, which the outbox's
  retention takes), their inbox records (`Inbox::erase_all`), and the
  audit event `customer_erased`. A number with a history cut (moved from
  another tenant) is refused whole, `409 erasure_crosses_binding` (a new
  code): the library's erasure has no time bound, and would reach the
  previous holder's hidden records. It answers
  `200 {erasure_id, phone_number_id, erased_at}`, nothing of what was
  found; no `Idempotency-Key` (a repeat is harmless); no identity in any
  answer, error, log, journal entry or audit event. Without
  `WA_SERVER_ERASURE_KEY`, `409 erasure_not_configured` (a new code;
  memory storage in development uses a throwaway key). Postgres migration
  8, `erasure`: the column `wa_server_events.contacts` (`TEXT[]`, filled
  at insert, no default, no table rewrite) and its partial GIN index
  `wa_server_events_contacts_idx`; rows from before it name nobody.
  Stable identifiers pending the owner's confirmation. The OpenAPI
  document gains the route, its two schemas, the tag and the scope
  (additive). In the core: `erasure` (`Erasures`, `ErasureJournal`,
  `LogJournal`, `ErasureKey`, `ErasureDeployment`),
  `outbox::event_contacts` and `NewEvent::contacts`,
  `audit::erasure_audit`, `Scope::Erasure`, `Operation::EraseCustomer`;
  `state::Settings::erasure` in the HTTP crate.

- **Received media in the service** (roadmap M2e, OPEN_QUESTIONS #43,
  parity row 45, now done in the service too; choices D77–D79, decided
  by the coordinator under the owner's delegation).
  `GET /v1/numbers/{pn}/media/{media_id}` downloads a media id the
  service recorded as received on that number for the caller's tenant
  (a customer's image, video, audio, document or sticker, or an edit into
  one, from the number's binding epoch on) with `GET /{media_id}`,
  without `phone_number_id`, with the number's token, then Meta's URL
  through the library's host allow-list, within the same limits and
  verified the same way. A media id recorded as received anywhere else
  (another number or tenant, an operator-only row, before the binding
  epoch) is `404 not_found` for a download and for
  `DELETE /v1/numbers/{pn}/media/{media_id}`, with nothing asked of Meta.
  Every other id, and every deletion, keeps Meta's check. No route or
  schema changed (the OpenAPI document is unchanged). Postgres migration
  7, `received media`: the column `wa_server_events.media_id` (no
  default, no table rewrite) and its partial index
  `wa_server_events_media_idx`, stable identifiers pending the owner's
  confirmation; rows from before it record none. In the core,
  `outbox::NewEvent::received_media`, `outbox::received_media_id`,
  `outbox::ReceivedMedia`, `outbox::RECEIVED_MEDIA_ROWS` and
  `media::Received`, `media::Media::received`; conformance cases
  `outbox::received_media` and
  `media::a_media_id_received_elsewhere_is_not_found_with_no_request`.
  The live check of which behaviour Meta has is still to run
  (OPEN_QUESTIONS #43 says how).

- **A number's registration and its two-step PIN in the service**
  (roadmap M3d; design §4.2, D6, and D65–D69 decided by the coordinator
  on 2026-11-02;
  parity rows 108 and 128, categories 20 and 35, coverage row 33).
  Routes, additive in `openapi/v1.json` (tag `registration`, scope
  `numbers`): `POST /v1/numbers/{pn}/request-code`, `…/verify-code`,
  `…/register`, `…/deregister` and `…/two-step-pin`, each over the
  core's `registration::Registration` with the number's own token,
  answering `200 {phone_number_id, status}`. The PIN is typed per attempt
  and stored nowhere: not in an answer, a log at any level, an error, an
  audit event, an idempotency record (a registration's key covers its
  number and region, never its PIN), an event or a metric; a body that
  does not parse is refused without quoting it; Meta's texts are dropped
  from the answers and the logs of these routes. Attempts are counted per
  number for every replica on the bundle's `KvStore`
  (`wa.server.registration`, pending the owner's confirmation), after
  ownership: registering and deregistering 5 in 72 hours, a code's
  request and check 10 an hour, `429` past them; new settings
  `WA_SERVER_REGISTRATION_ATTEMPTS`, `WA_SERVER_REGISTRATION_WINDOW`,
  `WA_SERVER_VERIFICATION_ATTEMPTS`, `WA_SERVER_VERIFICATION_WINDOW`. A
  deregistration names the number again in its body (`confirm`) and,
  like a PIN change, is a tenant audit event (`number_deregistered`,
  `two_step_pin_set`), which now names the number's id
  (`audit::Subject::phone_number_id`). `Idempotency-Key` on
  `request-code`, `register` and `deregister`.
- **Payments in the service** (roadmap P2, parity rows 38, now done in
  the service too, and 141; from `payments/payments-in/onboarding-apis`
  and `payments/payments-in/pg`, read on 2026-11-01).
  - **The payment messages**: `POST /v1/numbers/{pn}/messages` (and an
    inbox reply) takes `interactive` of type `order_details` and
    `order_status`, `action.parameters` as Meta's pages write them, read
    into the library's types with no key dropped and checked by the
    library's rules for the order's currency (an `order_status`, whose
    wire names no currency, by Brazil's, the wider) before the request;
    `422 unsupported_message_type` before.
  - **A new key scope, `payments`**, and seven routes under it: a WABA's
    payment configurations (`GET`, `POST
    /v1/wabas/{waba_id}/payment-configurations`; `GET`, `DELETE
    …/{configuration_name}`; `POST …/{configuration_name}/oauth-link`),
    an order's payment (`GET
    /v1/numbers/{pn}/payments/{configuration_name}/{reference_id}`) and
    its refund (`POST /v1/numbers/{pn}/payments/refunds`), over the
    core's `payments::PaymentConfigurations` and `payments::Payments`.
    A lookup and a refund look their configuration up in the number's
    own WABA first (`404` when it is not there, or when Meta answers
    another name, nothing read or refunded), and a configuration's name
    is one path segment (`/` and `\` refused). A creation, a new OAuth link and a refund take an
    `Idempotency-Key`; the answer kept for one has no OAuth link (the
    link is a credential the records never store), through the
    idempotency engine's new `Answer::keeping` and the HTTP adapter's
    `Success::json_keeping`. A refund, a creation, a removal and a new
    link are tenant audit events (`audit::payment_audit`: the
    configuration, and a refund's number, order, amount and Meta's
    refund id; an `outcome`, `unknown` for a call cut by a timeout).
    A refund requires an `Idempotency-Key` (`428
    idempotency_key_required`, a new error code, without one), and the
    OAuth link's answers carry `Cache-Control: no-store`. Decisions D50
    to D58 (design §10; D56 amended on 2026-11-02). Keys minted before do not carry the
    new scope: mint one that does.
  - The OpenAPI document is additive: five paths, the tag `payments`,
    eighteen schemas, the values `order_details`, `order_status` of
    `InteractiveType` and `payments` of `Scope`, and `action.parameters`
    an `anyOf` of the URL button's and a payment message's (Meta's
    object, `OrderParameters`).
- **The inbox's other routes in the service** (roadmap M2g; parity row
  111 now done on the service's side; design D60–D63, decided by the
  coordinator on 2026-11-02). Scope
  `inbox`, each from the number's binding epoch on, as M2a's routes:
  - `GET /v1/numbers/{pn}/conversations/{contact}/window`
    (`get_conversation_window`, read class): `{open, closes_at}`, `open`
    what a free-form reply would meet now (the reply's own checks, the
    library's `Inbox::check_reply` among them, run with nothing sent),
    `closes_at` the recorded window; a window the previous holder's
    customer opened shows neither. The conversation list's items gain
    the same `window` (`Conversations::list_with_windows`).
  - `POST /v1/numbers/{pn}/conversations/{contact}/read`
    (`mark_conversation_read`, send class, an optional
    `Idempotency-Key` over `Fingerprint::mark_conversation_read`):
    `unread` reset; with `{"notify_customer": true}`, one read receipt
    first (`messages/mark-message-as-read`, the number's token) for the
    latest inbound message only, never for one dated before the epoch
    or older than Meta's 30 days (`inbox::READ_RECEIPT_MAX_AGE`); a
    receipt Meta refuses resets nothing, nor does one answered after the
    number moved (the binding is read again before the reset: `503`).
    `204`, with no body and no `Content-Type`, replayed alike
    (`Success::no_content`).
  - `GET /v1/numbers/{pn}/messages/{message_id}` (`get_inbox_message`,
    read class): `{contact, message}` through `ConversationStore::message`;
    a message dated before the epoch is `404 not_found`, the answer for
    an id the number never had.
  - The OpenAPI document is additive only (513 lines added: three paths,
    the schemas `ConversationWindow`, `MarkConversationRead` and
    `NumberInboxMessage`, and the required `window` on `Conversation`;
    the one line removed is the comma after `unread` in its `required`
    list). Decisive tests: `conformance::inbox::
    the_previous_holders_message_window_and_receipt_never_reach_the_new_holder`
    and `marking_a_conversation_read_resets_unread_and_receipts_the_latest_inbound_message`
    on the core's memory backend, the memory crate's and live on
    Postgres; over HTTP the same two in `tests/inbox.rs` and
    `live_postgres.rs`, with the window route, Meta's refusal of a
    receipt, the scope, M1.3's table, M1.5's sentinel and M1.7's log
    capture over the new routes.
  - No new setting and no new stored name.

- **Live updates in the service** (roadmap M2b; design §4.5, D39–D43
  decided by the coordinator on 2026-11-01;
  parity row 10, categories 19 and 39, coverage row 33).
  Routes, additive in `openapi/v1.json`: `GET /v1/events/stream` and
  `GET /v1/numbers/{pn}/events/stream` (scope `events`,
  `text/event-stream`: `event: whatsapp` frames whose `id` is the
  event's sequence and whose `data` is the envelope `GET /v1/events`
  answers, a `: keepalive` comment every 15 s, and as a last frame
  `event: lagged` or `event: shutdown` with `{"after": n}`;
  `Last-Event-ID`, or `?after=`, resumes exactly after on any replica,
  `410 cursor_expired` and `422` on the cursor before the stream starts,
  `429 too_many_streams` past 20 streams of a tenant or 1,000 on a
  replica, with `Retry-After: 5`, `503 shutting_down`; a stream gives its
  place and its buffer back when it ends, whether or not its client
  takes the last frame, and ends with no last frame once its key or its
  tenant would no longer be admitted, asked again before it reads), and
  `GET /v1/events/{id}` (one of the
  tenant's events, whole; another tenant's id, an operator-only row's,
  a purged or malformed one `404 not_found`, alike). Operations
  `get_event`, `stream_events` and `stream_number_events`, rate class
  `read`. Settings: `WA_SERVER_STREAMS_PER_TENANT` (20) and
  `WA_SERVER_STREAMS_PER_REPLICA` (1000). In the core: the port
  `notify::EventNotifier` (`notify`, `subscribe`; `Hub`, `Subscription`,
  `Wakeup`, `LocalNotifier`) and `Backend::notifier`, a required method
  (a `Backend` of yours adds it: a `LocalNotifier` built once for one
  process, its database's notifications for several replicas);
  `Outbox::get`, with a default that pages; `live::Streams` and
  `live::LiveSettings`; `events::get_event` and `is_event_id`;
  `Authorizer::tenant_number` (step 4 alone); the conformance suite
  `conformance::live`, in `conformance::run`. Postgres: `PgNotifier`
  (`NOTIFY` on `EVENTS_CHANNEL`, `wa_server_events`, payload `<sequence>
  <tenant>`: stable identifiers pending the owner; one `LISTEN`
  connection per replica, outside the pool), no migration. The HTTP
  crate: `api::events` (`stream_routes`, and the event envelope and its
  schemas, moved from the axum adapter, which re-exports them; the
  document is unchanged for them), `AppState::open_streams`, the metric
  `wa_server_event_streams_open`, `listen::Limits::write_timeout` (both
  listeners close a connection that takes no byte of its answer for a
  minute, `WRITE_TIMEOUT`), and `begin_shutdown` ending every stream.
  Notifications are a wake-up
  only: each stream reads the outbox after its cursor when woken and
  every 15 s whatever it heard, so a lost one loses nothing.
  **Upgrade:** none for callers; a `Backend` implemented outside this
  repository gains `notifier()` (see Changed, breaking).
- **The payment templates and the payment webhooks** (roadmap P1c,
  parity rows 38, now done in the library, and 141; from
  `payments/payments-in/orderdetailstemplate`, `orderstatustemplate`,
  `payments/payments-br/orderdetailstemplate`, `payment-request-cta`,
  `payments/payments-in/pg` and `payments/payments-br/one-click-payments`,
  read on 2026-11-01).
  - **Templates** (`meta_whatsapp_client::templates`, the new types
    re-exported from `meta_whatsapp_client::payments`): the definitions'
    `Button::OrderDetails` and `Button::PaymentRequest`
    (`Button::order_details(text)`, `Button::payment_request(setting)`,
    which writes the label the method requires), and
    `TemplateDefinition::sub_category` and `display_format` (an order
    status template is `ORDER_STATUS`, an order details one
    `ORDER_DETAILS`); the sends' `TemplateMessage::order_details_button`
    (an `OrderDetailsParameters`, checked by its currency's rules as an
    `order_details` message's, the fields named in the template),
    `payment_request_button` (a `PaymentRequest`: a
    `PaymentRequestSetting`, Pix code, Boleto, payment link or one-click
    `PaymentRequestCard`, with an optional `BRL` amount) and
    `order_status` (a `TemplateOrderStatus`, India's rules), with the
    `ButtonSubType::OrderDetails` and `PaymentRequest`,
    `SendComponent::OrderStatus` and `Parameter::OrderStatus` they
    build. Checked before any request: an order details template is
    `UTILITY` or `MARKETING` with a `TEXT`, `IMAGE` or `DOCUMENT` header;
    a payment request button has its method's label, at most three in a
    template, each a different method, and then three buttons in all, a
    sample value and no card at creation; a payment request's card and
    amount (required for one-click, refused for Boleto and links, together
    for Pix, `BRL`, `offset` 100, positive); an order status other than
    `pending`; and a payment button or order status component whose
    parameter did not parse typed is refused rather than sent unchecked,
    as is any component or parameter of a send that lands in the
    catch-all (`SendComponent::Other`, `Parameter::Other`: a `type`
    spelled `Button`, an `index` that is not a number) holding an
    `order_details`, `payment_request` or `order_status` object, and a
    definition's `ORDER_DETAILS` or `PAYMENT_REQUEST` button that did
    not parse typed.
    Every creation and send example of the four pages is an exact-JSON
    test, both ways. The order types (`OrderDetailsParameters`, `Order`,
    `OrderItem`, `PaymentSetting`, `PaymentGateway`, `Currency`,
    `OrderUpdate`, …) now also implement `Deserialize`, refusing what
    they could not send back (an unknown currency or setting type, an
    order `status` other than `pending`).
  - **Webhooks** (`meta_whatsapp_webhooks::fields`): India's status of
    type `payment` is a `status_updated` event as before, now with
    `Status::status_type` (`StatusType::Payment`), `Status::payment`
    (`StatusPayment`: the order's `reference_id`, amount, currency, the
    `PaymentTransaction` with its gateway, status, method and error, the
    `PaymentRefund`s, and the gateways' echoed fields) and
    `Status::is_payment`; its `status` is the new
    `MessageStatus::Captured` or `MessageStatus::Pending`. Brazil's
    one-click confirmation is `InteractiveReply::PaymentMethod`
    (`PaymentMethodReply`: method, time, `reference_id`, last four
    digits, `credential_id`). Neither fails the change it arrives in: a
    `payment`, or its amount, method or error, that does not parse
    typed is `None`, a reply that does not is `InteractiveReply::Unknown`,
    `refunds` may be `null` and `notes` `[]`. Both pages joined the
    conformance sweep
    (their manifest status `Typed`; the `OutOfScope` status is gone
    with them), with two fixtures; the service has two new event data
    snapshots and no changed one, and no new event type.
  - **The service** sends the payment templates through
    `POST /v1/messages` (`type` `template`), checked by the library:
    until now a send's `order_details` and `payment_request` were
    refused on their key (docs/guides/server.md). A payment template's
    creation already passed and is now checked too.

- **Pre-verified phone numbers** (`meta_whatsapp_client::waba`, roadmap
  L11c, parity row 123, from `embedded-signup/pre-verified-numbers` and
  Meta's pre-verified number reference pages, read on 2026-11-01; the
  service's side is M3f). A partner portfolio's pool:
  `Business::add_pre_verified_number` (`POST /{Business-ID}/add_phone_numbers`,
  the number checked locally, a `CreatedPreVerifiedNumber`),
  `Business::pre_verified_numbers` and `pre_verified_numbers_stream`
  (`GET …/preverified_numbers`, `ListPreVerifiedNumbers` with
  `phone_number` and `code_verification_status`) and
  `Business::share_pre_verified_number`
  (`POST …/share_preverified_numbers`; Meta removed unsharing). Each
  number through `Client::pre_verified_phone_number`
  (`PreVerifiedPhoneNumber`): `get` (a `PreVerifiedNumber`), `request_code`,
  `verify_code` (the secret `phone_numbers::VerificationCode`, in the
  JSON body, never the URL), `partners` and `partners_stream`
  (`ListPreVerifiedNumberPartners`, Business nodes) and `delete`
  (irreversible, an explicit call nothing else makes). The bodies are
  the references' JSON, not the guide's query strings. No POST here is
  replayed after a timeout. A new numeric id,
  `meta_whatsapp_core::ids::PreVerifiedPhoneNumberId`
  (`pre_verified_phone_number_id`), checked when built and again as
  digits by every call before a request.
- **Several WABAs in one signup** (`meta_whatsapp_client::embedded_signup`,
  roadmap L11b, parity row 122; OPEN_QUESTIONS #5; the service's side is
  M3f). A new field and setter, `OnboardingRequest::every_granted_waba` /
  `every_granted_waba(true)`, off by default, and two new calls,
  `EmbeddedSignup::onboard_wabas` and `onboard_wabas_with_approval` (its
  approval an `FnMut`, called once per WABA, each recorded in that WABA's
  credit ledger in Solution Partner mode, where it is required). They
  exchange the code and inspect the token once, refuse the signup at
  `verify_assets`, before anything is read or stored, when the session
  info names a WABA (`waba_id`, `waba_ids`) the token was not granted
  (`granular_scopes`, `whatsapp_business_management`), then onboard the
  claimed WABA (else the newest grant) with the request as it is and,
  with the option on, every other grant in Meta's order (newest first),
  each through its own `verify_assets`, `approve`, `store_token`, tail
  and credit line, with no number registered and no coexistence sync,
  and only when Meta reports the claimed WABA's owner as its owner too
  (else it fails at `verify_assets`, and every other grant does, with no
  request, when that owner is unknown); another grant the vault already
  holds is left as it is, and one stored by another onboarding while
  this one runs is not replaced (stored with `put_if_absent`; it fails
  at `store_token`). `onboard_hosted` and `onboard_hosted_with_approval`
  now store the same way: their `holds` read was not a lock, and a
  code-flow or multi-WABA onboarding storing the WABA after it was
  replaced; such a hosted run now fails at `store_token`, the other
  record kept. The result,
  `WabasOnboarded` (`#[must_use]`; `is_complete`, `failures`,
  `onboarded`, `primary`, `get`), has one `WabaOnboarding` per WABA, its
  `WabaOutcome` `Onboarded`, `Held` or `Failed { error, steps_completed }`
  (`is_resumable` when the token was stored): a WABA that fails does not
  fail the call, and each is resumed on its own with `resume`.
  `onboard`, `onboard_with_approval` and `onboard_hosted*` refuse a
  request with the option on (a `ValidationError` on
  `every_granted_waba`, before any request); `resume` ignores it.
  Nothing new is stored. Additive: with the option off nothing changes.
  Tests in `embedded_signup::multi`.
- **SQLite stores** (`meta_whatsapp_adapters::store::{SqliteKvStore,
  SqliteConversationStore}`, new feature `sqlite`, also on the facade and
  in `full`; roadmap L8, parity rows 110, 111). sqlx's SQLite driver,
  the SQLite library compiled in (`sqlite-bundled`; no TLS, nothing to
  install). `store::sqlite::open(path)` (WAL, a 30-second busy timeout),
  `store::sqlite::memory()` (one connection the pool never closes) and
  `store::sqlite::migrate` / `migrate_with_prefix`, whose migrations are
  embedded from `migrations-sqlite/` under the same `TablePrefix` as
  Postgres, with a history of their own per prefix. Every write is one
  `BEGIN IMMEDIATE` transaction; times are microseconds; identifiers
  holding U+0000 are refused, content keeps it. `SqliteKvStore` decides
  expiry with an injectable `Clock` (`with_clock`) and has
  `purge_expired`. Both pass the conformance suites in `just test`, on an
  in-memory database and on a file shared by a pool of connections.
- **A Redis conversation store** (`meta_whatsapp_adapters::store::RedisConversationStore`,
  feature `redis`; roadmap L8, parity row 111): every key under one hash
  tag per store (`<prefix>{conversations:<prefix>}`, so stores of other
  prefixes hash to other slots), every write one Lua script,
  status updates a compare-and-swap decided in Rust; `with_prefix`,
  `with_retention`, `with_erasure_mode`; any connection `RedisKvStore`
  takes (`RedisTlsConnection` included). Needs persistence and
  `noeviction`. Passes the conversation suite live.
- **The inbox keeps the coexistence address book**
  (`meta_whatsapp_rs::inbox`, roadmap L8, parity row 69): `InboxSink`
  records `smb_app_state_sync` (`WebhookEvent::AppStateSynced`): an `add`
  as a synced contact under `synced_contact_key` (the BSUID, else the
  phone number without `+`), a `remove` under each key it names; a change
  without a timestamp or a usable id is skipped. `Inbox::contacts` and
  `Inbox::contact` read them back. A new switch,
  `RecordingSwitches::contacts`, on in `RecordingSwitches::ALL`: a sink
  built with `ALL` (the default) now records contacts too. The service
  does not, until roadmap M3b (design D38): its pipeline's inbox runs
  `meta_whatsapp_server_core::inbound::INBOX_RECORDING` (`ALL` with
  `contacts(false)`); the `app_state_synced` events still reach their
  tenant.
- **`trim_conversations` on the SQLite and Redis conversation stores**
  (roadmap L8, after B4). SQLite: one `BEGIN IMMEDIATE` transaction,
  ranking each conversation's rows on its conversation index, then the
  summaries whose latest message ranks beyond the cap deleted, then
  those rows. Redis: one script per conversation, at most 1024 rows each
  (a conversation further over its cap takes several), atomic with the
  appends; the layout gains `B:c:<pn>`, each number's conversations with
  a history (pending the owner's confirmation with the rest).
  `conversation_conformance::trim_one_number_of_every_row` gives the
  trace scans a trim's deleted rows.
- **`conversation_conformance::erase_one_person_of_every_record` and
  `purge_one_person_of_every_record`** (`meta_whatsapp_adapters::store`,
  roadmap L8's review): one person's records of every kind, erased or
  purged, and what an adapter's test must then find nowhere in its
  storage; the SQLite, Postgres and Redis adapters' tests scan for it.
  `run` gains `an_unbounded_limit_reads_everything`.
- **`conversation_conformance::ids_are_stored_once_per_store`**
  (`meta_whatsapp_adapters::store`, roadmap L8): today's rule for message
  ids (`OPEN_QUESTIONS.md` #33, still open), outside `run`; the memory,
  Postgres, SQLite and Redis stores pass it.
- **Payments in Brazil** (`meta_whatsapp_client::payments`, roadmap P1b,
  parity rows 38 and 141, on P1a's types). `Currency::Brl` selects
  Brazil's rules, as `Currency::Inr` selects India's (unchanged):
  `OrderDetailsParameters::brl` (total computed from the order) and
  `brl_simplified` (the total alone, no `order`, no header) send
  `payment_type` `br` (`PaymentType::Br`); `Amount::brl(centavos)`. New
  payment settings: `PixDynamicCode` (code, merchant name, key,
  `PixKeyType`, and `PixFlowType` for Pix with redirect),
  `PaymentSetting::boleto` (the digitable line) and `OffsiteCardPay`
  (one-click: the last four digits and your credential id); a payment
  link carries its `uri` alone. `OrderStatus::brl` sends an order update
  and a `PaymentUpdate` (`pending`, `captured`, `failed`, a timestamp),
  each optional; the new `OrderStatus` fields `payment` and `currency`
  (not sent) select the rules. Brazil's checks: `reference_id` at most
  60 characters, `payment_type` `br`, `offset` 100, a positive total,
  with an `order` the total equation and the subtotal (each item's sale
  price, or price, times its quantity: `Order::items_sum`; India's stays
  unchecked), a `retailer_id` on every item, an order status that may
  be `pending`. One currency's fields are refused in the other's orders
  (India's `payment_configuration`, beneficiaries, a header by media
  id, item images, importers, `quick_pay`, a payment link's success and
  cancel URLs and settings; Brazil's settings, `payment_type` `br` and
  `payment` update). Every message example of the five Brazil pages is
  an exact-JSON test (the one-click page's `payment_method` webhook is
  P1c's).
  None of the new fields is a secret: `Debug` shows them (the module
  docs say why, and what not to put in a `credential_id`).
- **A docs MCP server** (roadmap L22b, parity row 117, now done in the
  library too; from the MCP specification, revision 2026-07-28, and
  2025-11-25's lifecycle, read on 2026-11-01). `tools/docs-mcp`, the
  binary `meta-whatsapp-docs-mcp` (`just docs-mcp`), serves this
  repository's docs and consumer skills over MCP's stdio transport:
  `list` (every page, with its title and a skill's description),
  `search` (the sections holding every term of a query, each with its
  heading, line and a snippet) and `read` (a page, or one section by its
  heading or anchor). It speaks revision 2026-07-28 (per-request
  `_meta`, `server/discover`) and, after an `initialize`, 2025-11-25 and
  2025-06-18. A missing page or section, or a path outside the corpus,
  is a result with `isError: true`; no read leaves the corpus (no `..`,
  no absolute path, no file the walk did not list, no symbolic link),
  and every answer is bounded (40 KiB a read, 25 hits a search). A
  workspace member but not a default one, a binary only, on
  `serde_json` alone; no library crate depends on it. Setting it up in
  an MCP client: docs/dev-environment.md § The docs MCP server.
- **Animated stickers** (roadmap L19c, parity row 48, now done on the
  library's side, from `messages/sticker-messages` and
  `business-phone-numbers/media`, read on 2026-11-01): a new
  `meta_whatsapp_core::media::TargetFormat::AnimatedSticker` (an animated
  WebP, uploaded as `image/webp`, at most
  `media::ANIMATED_STICKER_MAX_BYTES`, 500 000 bytes: Meta's "500 KB"
  read as decimal, as L19b reads its figures). `FfmpegConverter` makes it
  from a GIF only (`ConversionError::InputRejected` for anything else,
  an animated PNG or WebP among them: ffmpeg 6.1 reads neither from a
  pipe), checked by its first bytes and by ffmpeg's own detection
  (`-format_whitelist gif`), and walked block by block before `ffmpeg`
  starts: one cut short of its trailer, with a block GIF does not define,
  a canvas over 2 Mi pixels, fewer than 2 frames or more than 500, more
  than 100 frames of 512 × 512 or larger (frames times pixels, 25 Mi in
  all), or longer than 10 s (WhatsApp's own rule for animated stickers)
  is `InputRejected`, and `ffmpeg` gets it without its comments, plain
  text and application extensions (XMP, an ICC profile, the loop count),
  with only the last graphic control extension before each frame, and
  without anything after its trailer (ffmpeg 6.1
  holds them in memory with the first frame: 60 MB of comments took it
  162 MB). Fixed arguments (`-max_pixels 2097152`, `-frames:v 500`,
  `-fps_mode vfr`, `-max_alloc 268435456`, no metadata) and a fixed
  ladder of sizes, frame rates and qualities on `libwebp_anim` (512 at
  the GIF's own rate, then 512, 384, 256, 192 and 128 at 15 down to 5
  frames a second), the aspect ratio and transparency kept, never
  enlarged, the whole ladder within `with_timeout`; the result's chunks
  checked (a RIFF size that is its length, `VP8X` with the animation
  flag, `ANIM` before at least two `ANMF` frames, none outside them).
  Frames all alike, which libwebp makes a still image of, are
  `InputRejected`. The
  sticker loops forever. `check_for(&[TargetFormat::AnimatedSticker])`
  checks for `libwebp_anim`.
- **Stickers and image resizing** (roadmap L19b, parity row 48, from
  `messages/sticker-messages` and `business-phone-numbers/media`, read
  on 2026-11-01): three new `meta_whatsapp_core::media::TargetFormat`s,
  `StaticSticker` (a static WebP, uploaded as `image/webp`, at most
  `media::STATIC_STICKER_MAX_BYTES`, 100 000 bytes), `Jpeg` and `Png`
  (8-bit, `image/jpeg` and `image/png`, at most `media::IMAGE_MAX_BYTES`,
  5 000 000 bytes): Meta's "100 KB" and "5 MB" read as decimal, under the
  upload check's binary reading, so that a converted file fits whichever
  Meta means. `FfmpegConverter` makes them from a PNG or a JPEG only,
  checked by its first bytes before `ffmpeg` starts (anything else is
  `ConversionError::InputRejected`) and again by ffmpeg's own detection
  (`-format_whitelist png_pipe,jpeg_pipe`: a JPEG-LS image or an
  animated PNG is refused there); with fixed arguments, the first frame
  only and no metadata (a JPEG's EXIF orientation applied to the
  pixels), at most 32 Mi pixels (`-max_pixels`) and 256 MiB a single
  allocation; brought under the limit by a fixed ladder of sizes and
  qualities (each attempt killed once past it, the aspect ratio kept,
  never enlarged, the whole ladder within `with_timeout`; an image no
  attempt brings under is `Error::Validation` on `input`), the result's
  header checked (a WebP whose RIFF size is its length and that is not
  animated, an 8-bit colour JPEG, an 8-bit RGB or RGBA PNG ending with
  its end chunk). A PNG is walked chunk by chunk before ffmpeg reads it:
  one cut short of `IEND` is `InputRejected`, and ffmpeg gets it without
  its text and EXIF chunks (`tEXt`, `zTXt`, `iTXt`, `eXIf`) and without
  anything after `IEND` (ffmpeg 6.1 inflates every `zTXt` and keeps the
  text: four 100 KB chunks took it 1.6 GB). The input's colour profile,
  one of at most 16 KiB (a JPEG's in a single chunk), is kept in a JPEG
  or PNG result; any other is dropped before ffmpeg reads it (see
  Security).
  Meta gives no sticker dimensions, and none
  is imposed. New:
  `FfmpegConverter::check_for(&[TargetFormat])`, which checks each
  format's encoder (libopus, libwebp, mjpeg, png); `check()` is
  `check_for(&[TargetFormat::OggOpus])`, as before. `with_timeout` now
  bounds a whole conversion, every attempt of an image's ladder together
  (a voice note's single run, as before). Animated stickers are not made
  yet (roadmap L19c).
- **Retention and auto-delete** in `meta-whatsapp-bot` (roadmap B4,
  parity row 91; over HTTP, M5k): module `retention`. A
  `RetentionPolicy` (`max_age`, `max_messages_per_chat`; keeps
  everything by default) deletes the stored chat history through the
  `ConversationStore` it is in, by age (`purge_before` at
  `now - max_age`) then by a cap per chat (the new
  `trim_conversations`, below), of one business number or every number:
  once (`RetentionPolicy::apply(store, number, now)`, what `Swept`
  says it deleted) or on a schedule (`RetentionSweeper`: a sweep at
  once, then every hour by default, on the bot's `Timer`, until its
  stop future completes; failures logged, retried next time; restricted
  with `number`). It is not the store's own `Retention`
  (`with_retention`, which `apply_retention` applies), and it is not
  erasure. Tests: `crates/meta-whatsapp-bot/tests/retention.rs` (memory,
  and live on Postgres), the decisive one
  `the_age_filter_deletes_exactly_what_is_older_*` (disabling the age,
  or the store's age filter, fails it).
- **A cap on each conversation's history**:
  `ConversationStore::trim_conversations(phone_number_id, keep_last)`
  (`meta-whatsapp-core`, roadmap B4), on every in-tree adapter (memory
  and Postgres in B4; SQLite and Redis with L8, below). Each
  conversation keeps its newest `keep_last` rows by `(timestamp, id)`,
  every row counting (live and synced messages, revokes' tombstones,
  messages an erasure redacted in a group), and the others are deleted,
  with the summary of a conversation whose latest message went (its
  newest rows all tombstones, or a cap of 0); every other summary stays
  as it was. Window events, ownership records, contact removals, synced
  contacts and identity links stay (design D35). Returns a `Purged`
  (messages and conversations; `Purged` now adds with `+=`). Memory:
  under the store's lock. Postgres: one statement under the existing
  purge lock (trims, purges and erasures take turns), ranking rows on
  the existing `messages_conversation_idx` (no migration, no new stable
  identifier) and deleting only rows of its snapshot, so an append at
  the same time is never lost; a summary is deleted only while it still
  names a deleted message (`FOR UPDATE`, in key order), so an append
  that moved it keeps it. Conformance:
  `trim_keeps_the_newest_rows_of_each_conversation` and
  `trims_racing_appends_lose_nothing`; live:
  `live_postgres_a_trim_keeps_the_summary_an_append_moved`,
  `live_postgres_trims_racing_appends_keep_every_new_message`,
  `live_postgres_a_trim_and_a_history_chunk_never_deadlock`, and the
  trims added to `live_postgres_the_locks_are_the_documented_ones`.

- **Embedded Signup in the service** (roadmap M3a; parity rows 120 and
  142 done on the service's side; design D70–D76, the coordinator's of
  2026-11-02). Scope
  `signup`: `POST /v1/signup/sessions` (`start_signup`) binds an attempt
  to the calling tenant for 15 minutes (the library's `SignupSessions`,
  `wa.es.session` unchanged) and answers what the page's `FB.init` and
  `FB.login` need; `POST /v1/signup/complete` (`complete_signup`) checks
  every input (`422` on `state`, `code`, `pin`, `event`, `body`; 16 KiB),
  refuses a claimed WABA another tenant holds (`409
  waba_owned_by_another_tenant`, decision D4) before the attempt is
  redeemed for the caller's tenant (`403 stale_attempt` otherwise), then
  onboards with the library's `onboard_with_approval`, whose approval
  binds the verified WABA and all its numbers (D4 again, atomically)
  before anything is stored, subscribed or shared; `GET
  /v1/signup/attempts` (`list_signup_attempts`) lists the tenant's
  attempts that stopped after their token was stored; `POST
  /v1/signup/resume` (`resume_signup`) resumes one from the stored token,
  no code, with a corrected PIN, from any process (another tenant's is
  `404 nothing_to_resume`). A stopped step is `502 onboarding_failed`
  with `step`, `resumable` and Meta's code and trace id, never its text
  or `details`. Both partner modes (`WA_ONBOARDING_MODE`): in Solution
  Partner mode the partner's system user is added and the credit line
  shared with the partner's system token only, the allocation recorded on
  the WABA's binding; a revoked business is funded again only by the
  operator, `POST /v1/admin/wabas/{waba_id}/credit-line/reshare`
  (audited `credit_line_reshared`). Offboarding: the tenant's `DELETE
  /v1/wabas/{waba_id}` revokes the line before it deletes the token and
  the bindings in Solution Partner mode, and so does an admin's deletion
  of a tenant, for each of its WABAs (decision D75; a failed revocation
  deletes nothing and is the answer; the admin unbind revokes nothing),
  each revocation audited `credit_line_revoked`; only the token and the
  binding the offboarding read before the revocation's calls are deleted
  (a WABA moved to another tenant meanwhile keeps its new holder's: the
  route answers `503`, the webhook is acknowledged and logged); the
  webhook pipeline acts on
  `account_update` (`PARTNER_APP_UNINSTALLED` of the deployment's app and
  `ACCOUNT_DELETED` offboard, `PARTNER_REMOVED` revokes at once, decision
  D14), each confirmed with Graph first (`debug_token` on the stored
  token; `WA_SERVER_ACCOUNT_UPDATE_CONFIRMATION`, `graph` by default, or
  `signature`). The vault's rotation (`POST /v1/admin/vault/rotate`,
  `meta-whatsapp-server vault rotate`) walks the records partner mode
  keeps past a binding too (credit ledgers, revocation markers:
  `wa_server_vault_records`), its answer gaining `records` and
  `failed_records`. Postgres migration 6 (`signup`) adds
  `wa_server_signup_attempts` and `wa_server_vault_records` (expand-only;
  their names pending the owner's confirmation). A new error code, `409
  signup_not_configured` (no `WA_APP_ID` or `WA_ES_CONFIG_ID`). The token,
  the PIN, the code and the state are in no answer, log, error, audit
  event or row. The OpenAPI document is additive only (852 lines added,
  one changed: a trailing comma). Decisive tests: acceptance tests M3.1
  to M3.4 in `tests/signup.rs` (M3.3 live on Postgres too), the log
  capture `tests/signup_logs.rs`, and the core's `conformance::signup`
  (memory, and live on Postgres). The production guide gains the vault
  key cadence (`OPEN_QUESTIONS.md` #9: at least yearly, at once on a
  suspected exposure, the old key dropped only when a rotation reports no
  failure).

- **OTP and authentication templates in the service** (roadmap M3c;
  parity row 98 partial on the service's side, zero-tap and previews left
  for M3g; design D8, and D45–D49, the coordinator's of 2026-11-01).
  Scope `otp`: `POST
  /v1/otp/issue` (`issue_otp`) sends a code with the tenant's
  authentication template and answers `200` with `sent` (`challenge_id`,
  `expires_at`), `cooling_down` or `rate_limited` (`retry_after_seconds`),
  under an optional `Idempotency-Key` whose fingerprint is keyed with
  `WA_OTP_PEPPER`; `POST /v1/otp/verify` (`verify_otp`) answers `200`
  with `verified`, `invalid` (`attempts_left`), `expired`,
  `too_many_attempts` or `not_found`. Both go through the library's
  `OtpService`, under the calling tenant's id as the namespace (tenant A's
  code is `not_found` at any other tenant, even on one sending number);
  the code is in no answer, log or error, and a failed send keeps Meta's
  code and trace id, never its text or `details`. The sending number is
  the one the tenant's OTP settings name, one of its own numbers, else
  the default OTP tenant's (`WA_SERVER_OTP_DEFAULT_TENANT`, the
  platform's number) while that tenant is active; none, a default tenant
  suspended, deleted or without settings, or a number no longer its
  holder's, is the new `409 otp_not_configured`. On the default tenant's
  number, its issue limit per recipient is shared by every tenant and
  purpose sending from it (`wa_server.otp.shared_rate`, keyed by an HMAC
  of the number and the recipient under `WA_OTP_PEPPER`; design D59,
  proposed), so N tenants cannot send one recipient N times the limit;
  `doctor` warns (`otp.default_tenant`) when `WA_SERVER_OTP_DEFAULT_TENANT`
  names a tenant missing, suspended, without settings or no longer
  holding its number. Admin: `GET`, `PUT` and `DELETE
  /v1/admin/tenants/{id}/otp` (the number, the template and its
  language, the library's limits, the issue limit never off; audited
  `otp_settings_set`, `otp_settings_cleared`), kept in
  `wa_server_tenants.settings` under `otp` (no migration). Scope
  `templates`: `POST /v1/wabas/{waba_id}/templates/authentication`
  (`create_authentication_template`), copy code or one-tap in one or
  more languages through Meta's bulk management, zero-tap refused (`422`
  on `otp_type`: its terms are the owner's to accept). Rate classes
  `otp_issue` (5/s, burst 5) and `otp_verify` (20/s, burst 20),
  `WA_SERVER_RATE_OTP_ISSUE`, `WA_SERVER_RATE_OTP_VERIFY` and their
  `_BURST`; the metric `wa_server_otp_outcomes_total`. In the core:
  `meta_whatsapp_server_core::otp` (`OtpCodes`, `Otp`, `OtpKeys`,
  `OtpDeployment`), `Admin::set_otp_settings`,
  `Templates::create_authentication`, the operations `issue_otp`,
  `verify_otp` and `create_authentication_template`, the conformance
  suite `otp`. The OpenAPI document gains four paths, the tag `otp` and
  fourteen schemas, additively.

- **The service's inbox routes** (roadmaps M2a and M2h; parity row 119 now done on
  the service's side, rows 91 and 111 partial; design D10). Scope `inbox`:
  `GET /v1/numbers/{pn}/conversations` (`list_conversations`) and `GET
  /v1/numbers/{pn}/conversations/{contact}/messages`
  (`list_conversation_messages`), paged by `limit` and `cursor`
  (`next_cursor`), and `POST
  /v1/numbers/{pn}/conversations/{contact}/messages`
  (`reply_to_conversation`), a reply to the conversation's contact
  (`ReplyMessage`: a `SendMessage` without `to`) through the library's
  inbox, `202 MessageAccepted`, recorded `accepted`, under an
  `Idempotency-Key`; refused before any request with `409
  customer_service_window_closed` outside the 24-hour window and `409
  thread_owned_elsewhere` while another app owns the thread, templates
  exempt. A number whose WABA moved from another tenant shows its holder
  nothing dated before its binding began, and a number Meta migrated from
  another tenant's WABA (neither WABA moving) nothing dated before it came
  under its tenant (hidden, never purged:
  `server_core::authz::history_from(waba, number)`, the later cut). Each
  number's moves are recorded (roadmap M2h): `NumberBinding` gains
  `attached_at` and `previous_tenant_released_at`, and a release (an
  unbind of its WABA, a binding that no longer lists it) leaves a
  `model::NumberTombstone`, which a new binding of the number reads
  (`NumberBinding::newly_bound`), on both backends; on Postgres, the
  additive migration 5, `number moves` (`0005_number_moves.sql`: the
  columns `wa_server_numbers.attached_at` and
  `wa_server_numbers.previous_tenant_released_at`, the table
  `wa_server_number_tombstones`; metadata only, no table rewrite; a number
  bound before it reads its WABA's start and `UNRECORDED_MOVE`, a move:
  fail closed). Its names are stable identifiers pending the owner's
  confirmation before the first release (architecture.md § Stable
  identifiers). The core's services are
  `meta_whatsapp_server_core::inbox` (`Conversations`,
  `ReplyChecksByNumber`, `conversation_key`) and
  `messages::{ReplyMessage, reply_message}`, with the conformance suite
  `conformance::inbox` (in `conformance::run`); `Operation` gains the
  three operations (`Operation::ALL` has 19). Two settings:
  `WA_SERVER_INBOX_RETENTION` (`keep`, the default, or a positive
  duration: the inbox store's own retention, which housekeeping now
  applies with `ConversationStore::apply_retention` under its turn) and
  `WA_SERVER_INBOX_REPLY_CHECKS` (the library's `ReplyChecks` per phone
  number id). The backends gain `MemoryBackend::with_inbox_retention`
  and `PgBackend::with_inbox_retention`, the binary
  `BackendFactory::open_with` (provided: it opens with `open` by
  default), `Config::inbox_retention` and `Settings::inbox_reply_checks`,
  and the HTTP crate `Grant::conversations` and `AppState::clock`. The
  OpenAPI document gains the two paths, the tag `inbox` and the schemas
  `Conversation`, `ConversationList`, `InboxMessage`, `InboxMessageList`,
  `MessageDirection` and `ReplyMessage` (additions only). Conformance:
  `records::a_numbers_moves_are_recorded`,
  `races::a_number_taken_while_released_records_the_move` (and
  `races::Report::releases`),
  `inbox::a_number_migrated_between_two_tenants_wabas_hides_its_history`.

- **The service's routing after a move, and the bind generation**
  (roadmap S2b, design D36; parity rows 9 and 112 now done on the
  service's side). Three settings, documented in the server guide:
  `WA_SERVER_UNDATED_AFTER_MOVE` (`operator_only`, the default, or
  `current_holder`), `WA_SERVER_UNDATED_AFTER_MOVE_WINDOW` (`169h`, 7
  days and an hour) and `WA_SERVER_MOVE_SKEW_MARGIN` (`0s`), in the core
  as `events::MoveRules` and `events::UndatedAfterMove`
  (`Inbound::with_move_rules`). Every backend records each WABA's last
  unbinding (`model::WabaTombstone`, written with every unbind; a
  deleted tenant counts as another tenant) and reads it into a new
  binding's `WabaBinding::previous_tenant_unbound_at`, and counts a
  binding's attaches in `WabaBinding::generation`, which a refresh (an
  attach of the WABA to the tenant holding it) moves and
  `BindingEpoch::generation` carries. On Postgres, an additive migration
  4 (`0004_waba_moves.sql`, "waba moves": the columns
  `wa_server_wabas.generation`, default 1, and
  `wa_server_wabas.previous_tenant_unbound_at`, default the Unix epoch,
  `UNRECORDED_MOVE`, and the table `wa_server_waba_tombstones`), whose
  names are new stable identifiers pending the owner's confirmation
  (docs/architecture.md § Stable identifiers). The conformance suite
  holds every backend to it: `records::a_move_is_recorded`,
  `records::a_refresh_moves_the_generation`, the `invariants` guard cases
  (`a_first_onboarding_keeps_its_first_second`,
  `the_skew_margin_applies_after_a_move_only`,
  `an_undated_event_after_a_move_waits_out_the_window`),
  `capabilities::failed_before_a_refresh_marks_nothing`, and the
  `webhooks` cases through the pipeline.
- **MongoDB in the dev container and CI** (roadmap S8, for S9, S17 and
  S18): a `mongodb` service in `compose.test.yaml` (`127.0.0.1:57017`) and
  a `mongodb` sidecar in the devcontainer, both `mongo:7.0.45-jammy` run
  as a single-node replica set (`--replSet rs0`; multi-document
  transactions need a replica set), initiated by its healthcheck on the
  first run and healthy once primary. `META_WHATSAPP_RS_TEST_MONGODB_URL`
  (with `directConnection=true`: the set's member address is the
  container's own `localhost`) is exported by `just test-live` and set in
  the devcontainer, whose image gains `mongosh` for `just
  test-live-clean`, which now drops `wa_test_*` databases on MongoDB too.
  The smoke test, `live_mongodb_replica_set_commits_a_multi_document_transaction`
  in meta-whatsapp-adapters' `tests/live_mongodb.rs`, commits a
  transaction across two collections and aborts another; under
  `META_WHATSAPP_RS_REQUIRE_LIVE=1` a missing URL fails it. The `mongodb`
  driver (Apache-2.0) is a dev-dependency of meta-whatsapp-adapters only,
  without default features and with `rustls-tls-aws-lc` (an explicit
  aws-lc-rs provider, not `ring`): no library build links it. The server
  image is under the SSPL and only runs as a test service.
- **An `Outbox` spike on MongoDB** (roadmap S9, design §8.2): a new
  service crate, `meta-whatsapp-server-store-mongodb` (`publish = false`,
  a workspace member but not a default one, not composed into the
  binary), whose `MongoOutbox` implements the core's `Outbox` port on a
  replica set, with the `mongodb` driver (3.9, `rustls-tls-aws-lc`, no
  `ring`). Each insert is one multi-document transaction that writes the
  guarded binding's document (so that an unbinding conflicts with it:
  MongoDB's snapshot transactions see write-write conflicts only) and
  draws its sequence from its stream's document (so a stream's inserts
  commit in sequence order), tried again on a write conflict for 2
  seconds, then `StorageError::Busy`; the route guard is the core's
  `RouteGuard::admits`. Retention cuts each stream's prefix in
  transactions of at most 1,000 events that record their mark, with no
  lock of its own; a deleted tenant's stream is purged by
  `MongoOutbox::forget_tenant`. The core's conformance suites pass live
  against the S8 replica set with it as a bundle's outbox (the outbox
  cases, the cross-port invariants, the insert raced against a move, and
  `conformance::run` whole), the bundle's other ports being the memory
  backend's and its bindings mirrored into the outbox's database by the
  test fixture (the records are S18). `just test-live` runs its
  `tests/live_mongodb.rs`. Its collections (`wa_server_events`,
  `wa_server_event_streams`, `wa_server_wabas`), fields and index names
  are new stored names, pending the owner's confirmation before the first
  release (docs/architecture.md § Stable identifiers). No port changed.
  It answers the two `Outbox` methods added since it began as Postgres
  does: `received_media` (roadmap M2e) from a `media_id` kept at insert
  beside a `media_order` (an `ObjectId`, ordering one millisecond's rows)
  under the partial index `wa_server_events_media_idx`, and `get` (M2b)
  with one lookup by `_id` in the tenant's own stream; those field and
  index names are new stored names too, pending the same confirmation.
  It answers `erase_contacts` (roadmap M2f) as Postgres does too: an
  insert keeps the event's `NewEvent::contacts` as a `contacts` array of
  `wa_server_events` (absent when it names nobody), and the erasure
  deletes, whole, the rows whose `tenant_id` is the tenant (never an
  operator-only row, which has none), whose `phone_number_id` is the
  number and whose `contacts` hold one of the identities, through the
  partial multikey index `wa_server_events_contacts_idx` (over the rows
  holding `contacts`), answering how many rows went; the field and the
  index name are new stored names, pending the same confirmation.
  With the driver a normal dependency, `cargo deny check` met
  `tiny-keccak`'s CC0-1.0 licence (reached through the driver's
  `macro_magic`): the owner allowed CC0-1.0 on 2026-11-02, see
  "Licences decided by the owner" below.
- **MongoDB library adapters** (roadmap S17): the feature `mongodb` of
  meta-whatsapp-adapters and of the facade (in `full`), with
  `adapters::store::MongoKvStore` and `MongoConversationStore` on a
  replica set, `store::mongodb::migrate` creating their collections and
  indexes, and the driver (`mongodb` 3.9, `rustls-tls-aws-lc`, no `ring`)
  re-exported as `store::mongodb::mongodb`. `MongoKvStore` makes each
  operation one document's atomic update, computed by an aggregation
  pipeline against the server's clock (`$$NOW`), its upserts filtered on
  the `_id` alone and `put_if_absent` told by a per-call claim in the
  stored document (`claim`); compare-and-swap
  filters on the expected version; a delete leaves a tombstone that keeps
  the version, which a TTL index removes ten minutes later, and a
  version is the larger of the stored one plus one and the server's
  milliseconds times 2^20, so a key's versions keep increasing once its
  document is gone. `MongoConversationStore` writes what touches several
  documents in one multi-document transaction, tried again after a write
  conflict for 10 seconds (`with_busy_after`) and then
  `StorageError::Busy`; every append writes its conversation's summary
  (an `appends` counter), so an erasure and an append of one conversation
  never leave a message without its summary. Message content is kept as
  BSON strings, U+0000 included, and payloads as their JSON text.
  Instants are milliseconds. Both library conformance suites run live
  against the S8 replica set in `just test-live` (`live_mongodb_*`);
  they were written without a MongoDB to run on, and CI's run is their
  first. The collections (`wa_kv`, `wa_messages`, `wa_conversations`,
  `wa_window_events`, `wa_thread_owners`, `wa_synced_contacts`,
  `wa_identity_links`), their fields, their index names and the
  version's encoding are new stored names, **pending the owner's
  confirmation before the first release** (docs/architecture.md § Stable
  identifiers); the key/value namespaces stored under them are the
  library's, unchanged. `just features` checks the feature alone.
- **Licences decided by the owner, 2026-11-02** ("Yes, upgrade deny";
  roadmap § Owner touchpoints): CC0-1.0 is allowed, added to
  `deny.toml`'s `allow` list with the decision beside it, for
  `tiny-keccak` through the `mongodb` driver (roadmap S9, S17); and
  design D20 (a) is a yes, BlueOak-1.0.0 allowed for `minicbor` and
  `minicbor-serde` only, an exception roadmap S10 added to `deny.toml`
  when CrateStack entered the workspace (none was added before it).
- **The coexistence sync inside onboarding**
  (`meta_whatsapp_client::embedded_signup`, roadmap L11d, parity rows
  124 and 69; OPEN_QUESTIONS #7; the service's side is M3b). After a
  coexistence onboarding (`FinishKind::WhatsappBusinessAppOnboarding`),
  `onboard`, `onboard_with_approval` and `resume` end with two new steps,
  `steps::SYNC_CONTACTS` (`sync_contacts`:
  `POST /{PHONE_NUMBER_ID}/smb_app_data`, `sync_type`
  `smb_app_state_sync`) and `steps::SYNC_HISTORY` (`sync_history`,
  `history`), with the business token, after the subscription and a
  Solution Partner's credit line, in the order of
  `embedded-signup/onboarding-business-app-users`. On by default; a new
  field and setter, `OnboardingRequest::coexistence_sync` /
  `coexistence_sync(false)`, turns them off, and
  `Onboarded::needs_coexistence_sync()` is unchanged. Meta's answers are
  in a new field, `Onboarded::coexistence_sync`
  (`Option<CoexistenceSync>`: per request, `SyncOutcome::Requested` with
  its `request_id`, or `Refused` with `2593107` or `2593108`, recorded
  and reported, not a failure). Meta allows each request once per
  number within 24 hours, so each is claimed before it is posted in a
  plain JSON record (new namespace `COEXISTENCE_NAMESPACE`,
  `wa.es.coexistence`, keyed by phone number id, scoped to the stored
  token record; pending the owner's confirmation as a stable
  identifier), and a `resume` never posts one that was answered or
  whose answer was lost (it fails at that step with a `ValidationError`
  on `coexistence_sync` until the request turns the sync off); one Meta
  refused before doing anything is asked again; a record of a later
  onboarding of the number is never taken over (the step fails, posting
  nothing). At most once, not exactly once: a process stopped between a
  claim and its answer leaves the number to the documented manual way
  out (a call that clears a claim is a follow-up). Hosted signup syncs
  nothing (Cloud API only). Additive, but a default change for
  coexistence onboardings: they now send two more requests, and a
  scripted test of one needs their answers.
- **Dead letters for webhook events a sink refuses permanently**
  (`meta_whatsapp_webhooks::deadletter`, roadmap L21a,
  `OPEN_QUESTIONS.md` #30). A sink says an event will never go through
  with the new `SinkError::Permanent` (`SinkError::permanent`,
  `is_permanent`; `meta-whatsapp-core`); every other error, and every
  error a sink does not classify, stays transient, so nothing changes
  for a sink that does not opt in. With
  `WebhookHandlerBuilder::dead_letters(DeadLetters::new(kv))`, such an
  event is written to a typed store on `KvStore`, its dedup claim marked
  done, and the rest of the batch delivered and acknowledged
  (`DeliveryReport::dead_lettered`, a `tracing::error!` with the letter,
  kind and number only); a failed write releases the claim and answers
  `500`, and without a store a permanent error answers `500` as before.
  The store is bounded by count (a ring of 1000 by default, the oldest
  overwritten), age (14 days: its retention of the personal data an
  event holds) and size (256 KiB per event, a larger one kept without
  its content); `get`, `list`, `remove`, `replay(id, sink)` and
  `replay_all(sink)` (past the dedup guard; a letter whose event no
  longer decodes is counted as failed, not fatal) handle the letters, and
  `erase(phone_number_id, contacts)` removes a person's through a
  per-contact index (every identifier the event gives: BSUIDs, parent
  BSUIDs, phone numbers). The facade's
  new `meta_whatsapp_rs::erasure::Eraser` erases a person from the
  conversation store and the dead letters together (`Erasure`).
  `FanoutSink` now returns a transient error before a permanent one.
  New store namespaces, **pending the owner's confirmation before the
  first release**: `wa.webhook.deadletter` and
  `wa.webhook.deadletter.contact` (docs/architecture.md § Stable
  identifiers). Tests:
  `a_batch_with_one_permanent_failure_delivers_the_others_and_dead_letters_it`,
  `post_is_200_when_a_permanent_failure_is_dead_lettered`,
  `erasing_a_contact_removes_their_dead_letters`,
  `every_person_a_fixture_event_names_is_indexed`,
  `the_keys_are_pinned_and_hashed`, `the_record_bytes_are_pinned`.
- **`llms.txt` and `meta-whatsapp-server doctor`** (roadmap L22a,
  parity row 117, now done in the service; from `webhooks/overview`,
  `webhooks/create-webhook-endpoint`, `solution-providers/manage-webhooks`
  and the Graph API reference's `app/subscriptions` and
  `webhooks/subscriptions-edge`, read on 2026-11-01).
  `docs/public/llms.txt` indexes the guides, the design and planning
  docs and every consumer skill in the llms.txt convention, each link
  the file's Markdown on `main`; the docs site serves it at its root,
  and `crates/meta-whatsapp-rs/tests/llms_txt.rs` refuses a link to a
  missing file and an unlisted guide or skill. The service's
  `doctor` command (`meta_whatsapp_server::doctor`: `Doctor`, `Report`,
  `Check`, `Status`) prints one line per check, `OK`, `WARN`, `FAIL` or
  `SKIP`, and exits non-zero on a `FAIL`: every configuration refusal
  by variable (not only the first), the backend `serve` would open and,
  on Postgres, its migration histories read by `SELECT` (pending
  service migrations fail with `WA_SERVER_MIGRATE=skip`, warn with
  `auto`), the app's `whatsapp_business_account` subscription and its
  fields (`GET /{app-id}/subscriptions` with the app token; `messages`
  and `account_update` required, `REQUIRED_FIELDS`, eleven more
  recommended, `RECOMMENDED_FIELDS`), each bound WABA's token
  (`debug_token`: valid, this app's, not expired, both WhatsApp
  permissions, a grant naming the WABA; up to `MAX_WABAS`) and the app's
  subscription to it (`GET /{waba-id}/subscribed_apps`), and the
  Solution Partner's system token. It only reads (no migration, the
  vault opened without re-encryption on read, `GET`s only, through the
  library's client) and prints no secret. The server crate depends on
  `serde` for the subscriptions answer.
- **A token-expiry signal** (`meta_whatsapp_client::embedded_signup`,
  roadmap L11e, parity row 6; OPEN_QUESTIONS #8; the service's event is
  M3e). `TokenVault::token_expiry(&waba_id, lead)` answers, on the
  vault's clock, with a `TokenExpiry` (`Copy`, times only, no secret):
  `Never` when no expiry is recorded, `Fresh`, `ExpiresSoon { expires_at,
  remaining }` when `expires_at - now` is at most `lead` (`now + lead`
  included), `Expired` when `expires_at <= now` (as
  `StoredBusinessToken::is_expired`); `is_due()` (the last two) and
  `expires_at()`. `DEFAULT_EXPIRY_LEAD` is 7 days. It reads the record's
  clear `expires_at` and decrypts nothing (no key needed, no write, no
  re-encryption on read); a record naming another WABA, or of another
  record version, is refused (`CryptoError::Malformed`). The clear copy
  is not authenticated: `StoredBusinessToken::expiry(lead, now)` gives
  the same answer on a token `get` decrypted, and `TokenExpiry::at` is
  the classification on its own. The vault cannot list its records:
  call it for each WABA you hold. Additive: the stored format
  (`wa-rs/token-vault/v1`) is unchanged.
- **`rediss://` for the Redis store** (`meta_whatsapp_adapters::store::RedisTls`,
  feature `redis`; roadmap L21c, OPEN_QUESTIONS #19): `RedisTls::builder()`
  builds a rustls `ClientConfig` on an explicit aws-lc-rs provider, never
  the process default, trusting the platform's store
  (`rustls-platform-verifier`, as the reqwest transport does) or only the
  CAs given to `root_certificates_pem`, with an optional client
  certificate (`client_auth_pem`); `RedisTls::from_client_config` takes a
  configuration of your own. `RedisTls::connect("rediss://…")` does the
  handshake (tokio-rustls) and hands the stream to redis-rs, returning a
  `RedisTlsConnection` for `RedisKvStore::new` that reconnects on its own
  and never replays a command; the server's certificate must name the
  URL's host (an IP host an IP address of the certificate), and a
  `#insecure` URL is refused. redis-rs's
  own TLS features stay off: it builds its configuration with
  `ClientConfig::builder()`, which panics when both rustls providers are
  linked and no default is installed. `store::rustls` re-exports the
  rustls it is built on. The `redis` feature now pulls rustls,
  tokio-rustls and rustls-platform-verifier (crates reqwest already
  brought). Tested live against a TLS-only Redis requiring client
  certificates (`redis-tls` in compose.test.yaml and the devcontainer,
  certificates generated by `tools/test-tls/generate.sh`;
  `META_WHATSAPP_RS_TEST_REDISS_URL`, `…_CA`, `…_CLIENT_CERT`,
  `…_CLIENT_KEY`), in test binaries that link `ring` beside aws-lc-rs
  (an adapters dev-dependency), and in-process against certificates each
  test makes (`tests/redis_tls_handshake.rs`, rcgen as a dev-dependency):
  a trusted certificate for another name or address refused, the
  handshake bounded by the connection timeout, `AUTH` and `SELECT` sent
  again on a reconnect, concurrent commands sharing one failed attempt.
- **Payments in India** (`meta_whatsapp_client::payments`, roadmap P1a,
  parity rows 38 and 141; Brazil is P1b, the templates' payment buttons
  and the payment webhooks P1c, the service's routes P2). The
  `order_details` and `order_status` interactive messages are typed:
  `Interactive::OrderDetails` (boxed) and `Interactive::OrderStatus`,
  built from `OrderDetails` and `OrderStatus` (`OutboundMessage::new(to,
  details)`), instead of `MessageContent::Raw`. Payment settings: a UPI
  intent link, a payment link (with `payment_type` `upi`) or a payment
  gateway (`PaymentGateway`: `BillDesk`, Razorpay, `PayU` or Zaakpay and
  their own fields, a preferred UPI app, the enabled payment options),
  or the older `payment_configuration`. Amounts are `Amount { value,
  offset }` (`Amount::inr(paise)`), and `OrderDetailsParameters::inr`
  computes the total from the order (`Order::total`). Every rule the
  pages state is checked before any request, naming the JSON path:
  lengths (body 1024, footer 60, `reference_id` 35 of letters, digits,
  `_`, `-`, `.`, item names 60, descriptions 60 and 120, the gateways'
  fields), `offset` 100 for INR, a positive total equal to `subtotal +
  tax + shipping - discount` (summed in `u128`, never overflowing), at
  least one item, an item's origin and importer without a `catalog_id`
  (except with the older `payment_configuration` alone, whose page
  makes them optional), custom images on at most 10 items and never
  with a `retailer_id` or `catalog_id`, beneficiaries (India, a 6-digit
  PIN code), and an `order_status` message's `reference_id` and new
  status (never `pending`). The subtotal is not checked: every India example
  with a `sale_amount` breaks the rule. Where the pages disagree
  (`payment_settings` an array, `importer_address` an object,
  `partially_shipped`, `parameters` an object), the examples win; the
  module docs list each case. `Client::payments(phone_number_id)` reads
  a payment (`lookup`: its transactions, refunds and the gateway fields
  sent, the lookup's error envelope reaching the caller as
  `Error::Http`) and refunds one (`refund`: `value` and `offset` sent as
  strings, as documented; never replayed after a timeout).
  `Client::payment_configurations(waba_id)` lists, gets, creates
  (`CreatePaymentConfiguration`), regenerates the OAuth link of, and
  deletes payment configurations; the OAuth link is a `SecretUrl`, kept
  out of `Debug` (`PaymentOauthLink`'s hides its path too), decode
  errors and the body of a refusal that is not Meta's envelope, and
  neither creation nor
  regeneration is replayed after a timeout. The WhatsApp Payments terms
  of service stay the business's to accept, through the link in Meta's
  `134011` error (`131005` from the onboarding calls): no call accepts
  them.
- **Hosted Embedded Signup** (`meta_whatsapp_client::embedded_signup`,
  roadmap L11a, parity row 121; OPEN_QUESTIONS #11; the service's side
  is M3f). `HostedSignup::new(waba_id, owner_business_id)`, from the
  `account_update` `PARTNER_ADDED` webhook's `waba_info`, and
  `EmbeddedSignup::onboard_hosted(&signup, &system_token, &request,
  &vault)` (and `onboard_hosted_with_approval`, required for a Solution
  Partner): step `fetch_token` (new, in `steps`) asks
  `POST /{owner_business_id}/system_user_access_tokens` for the business
  token with your system user token and its `appsecret_proof` under the
  app secret, in a form body with `fetch_only=true`
  (`Business::system_user_access_token`; `HostedSignup::token_request`
  swaps the request, a generation never replayed), then runs the code
  flow's steps, now shared with `onboard`: `debug_token`,
  `verify_assets` (which also refuses a WABA whose owner, as Meta
  reports it, is another business than the webhook's), `approve`,
  `store_token` (the same `wa.token` record), `subscribe_app`, the
  credit line steps of a Solution Partner, `register_phone`.
  `OnboardingRequest::for_hosted` builds the request (no code; the
  session info of `HostedSignup::session`), and `resume` takes it after
  a failure past `store_token`; before it, nothing is spent and the call
  can be made again. `PARTNER_ADDED` also comes for the code flow's and
  coexistence's onboardings, and may be delivered again: `onboard_hosted`
  refuses a WABA the vault already holds, before any request, rather
  than replace its token (delete the record first to onboard it again).
  Additive: `onboard` and `resume` are unchanged.
- **Media conversion** (roadmap L19, parity row 48, from
  `business-phone-numbers/media` and `messages/audio-messages`): a new
  port, `meta_whatsapp_core::media::MediaConverter`, an object-safe
  async trait (`convert(MediaInput, TargetFormat) -> Result<ConvertedMedia>`),
  and `TargetFormat::OggOpus`, a voice message's mono Ogg Opus, uploaded
  as `audio/ogg` (`mime_type`, `extension`, `max_bytes`: core's
  `media::AUDIO_MAX_BYTES`, 16 MiB); `MediaInput` and `ConvertedMedia`
  show only their length in `Debug`. `meta_whatsapp_client::media`
  re-exports them and adds `Media::upload_converted(converted, stem)`
  (uploaded as the format's type, named `stem.ogg`, checked by
  `validate_upload` first). A new error node,
  `Error::Conversion(ConversionError)` (`BinaryMissing`, `EncoderMissing`,
  `Timeout`, `InputRejected`, `OutputInvalid`, `Killed`; `Error::conversion()`),
  with existing kinds, retryable only on `Timeout`, never
  `may_have_been_sent`; no `ErrorKind` is added, so the service's error
  codes are unchanged. `meta_whatsapp_adapters::media::FfmpegConverter`
  implements the port behind a new `ffmpeg` feature of the adapters and
  the facade (off by default; in `full`): it runs an `ffmpeg` you install
  (`with_program`, else `ffmpeg` on `PATH`) with fixed arguments, the
  input on stdin and the result on stdout, its input protocols
  restricted to the pipe and its input formats to recording formats,
  bounded in input (`with_max_input_bytes`, 64 MiB; refused as
  `Error::Validation` on `input`), output (the 16 MiB upload limit),
  time (`with_timeout`, 60 s; killed past it) and single allocations in
  `ffmpeg` (`-max_alloc`, 16 MiB), its environment reduced to `PATH`, its
  stderr withheld, an MP4 whose index follows its media data put index
  first in memory (a pipe cannot seek back to it), an input with no audio
  refused, the result checked to be mono Ogg Opus; `check()` finds a missing binary or
  libopus at startup. Nothing is linked, and the service's image gains
  no `ffmpeg`. Images into stickers and resizing are not converted
  (roadmap L19b). For contributors: the real-`ffmpeg` tests
  (`crates/meta-whatsapp-rs/tests/ffmpeg.rs`) skip without one unless
  `META_WHATSAPP_RS_REQUIRE_FFMPEG=1`, which CI sets after installing
  `ffmpeg` on its runner; `META_WHATSAPP_RS_TEST_FFMPEG` names the
  binary (docs/dev-environment.md).
- **Max price, reach estimates and welcome message sequences**
  (`meta_whatsapp_client::marketing`, roadmap L13, parity rows 137 and
  138, from `marketing-messages/pricing`,
  `marketing-messages/pricing/enroll-max-price`,
  `marketing-messages/pricing/duplicate-templates` and
  `ctwa/welcome-message-sequences`, read on 2026-11-01).
  `MarketingBusiness::sign_max_price_agreement(&MaxPriceAgreementSigner)`
  (`POST /{BUSINESS_ID}/max_price_agreements`) **signs Meta's Max Price
  Beta Agreement on the business's behalf**, a legal act: it is its own
  explicit call, sent once whatever the `RetryPolicy` (not replayed
  after a timeout, nor on Meta's HTTP 429 within 5 minutes of the last
  email), and no other call makes it (a max-price send, a duplicate, a
  reach estimate or a template update never signs, and Meta's "sign the
  agreement" refusals are returned as they come);
  `MarketingBusiness::max_price_agreement()` reads its state
  (`AgreementStatus`: `none`, `pending`, `accepted`). Neither call's
  errors quote the signer's name or email.
  `MarketingAccount::duplicate_template(&DuplicateTemplate)` clones an
  approved marketing template at another `MaxPrice`
  (`source_template_id`, `name`, `optimization_spec`; answering a
  `DuplicatedTemplate`, with its `source_template_id`), and
  `MarketingAccount::reach_estimate(&ReachEstimateQuery)` estimates
  deliveries and costs at several max prices (`GET
  /{WABA_ID}/reachestimate`, `DateInterval` `L1D` to `L28D`).
  `Client::marketing_template(id)` reads, sets and clears a template's
  max price (`MarketingTemplate::max_price`, `set_max_price`,
  `clear_max_price`, the two nulls Meta requires). A `MaxPrice` is
  checked first: `bid_amount` 1 to `i32::MAX` per 1,000 deliveries
  (`MaxPrice::per_delivery` converts from a per-delivery price), at most
  240 country multipliers, each keyed by an alpha-2 code and in (0, 10].
  `Client::welcome_sequences(waba)` (`WelcomeSequences`): `create`,
  `update`, `list`, `get` and `delete` Click-to-WhatsApp welcome message
  sequences (`WelcomeMessage`: text, prefilled message, ice breakers),
  sent as the guide's form. Core: `ids::WelcomeSequenceId` (opaque).
  Meta withdrew the partner allow list with the open beta of 2026-10-01
  (a partner's agreement covers its shared and managed client WABAs), so
  there is none to wrap; a GIF header's send-time parameter is still
  shown by no page, so none is typed.
- **Durable scheduling** in `meta-whatsapp-bot` (roadmap B3, parity row
  90, now done in the library; design D29), from
  `templates/marketing-templates/per-user-limits` (read on 2026-11-01).
  The module `jobs`: `KvJobs`, a typed store on `KvStore` (no new
  port), keeps `Job`s (an id of yours, `JobId`; one business number; a
  due time; the recipients, each person once; a JSON payload) and
  `schedule`s, `cancel`s, `rerun`s and reads (`get`, a `ScheduledJob`)
  them; a `JobRunner` (`JobRunner::builder`: an outbound or a client, a
  `Pacer`, a composer that makes each recipient's message from the job,
  a `BroadcastPolicy`, a lease, retries, a runner id) sends those due,
  one `tick` at a time or with `run_until`. Due times are bucketed by
  the minute (`BUCKET_SECONDS`, `BUCKET_PAGE_CAPACITY` ids a page, then
  the next) under a cursor naming the oldest minute still to read; a
  runner claims a due job by compare-and-swap with a lease naming it
  (2 minutes, renewed before a send at half), so two runners on one
  store send it once and a crashed runner's job is resumed by another
  once its lease expires; it sends through a paced `Broadcast`, after
  checking the job is still its own and not cancelled and after creating
  the recipient's marker (`put_if_absent`): a resumed job skips the
  recipients marked, and a send whose outcome is unknown (a timeout, a
  runner that stopped mid-send) is never resent (`JobSummary::unknown`).
  A pass that leaves recipients provably unsent is retried with backoff
  (5 retries, 30 s doubling to 30 min), then stopped. Each sent message's
  id is kept 7 days: a `131049` status webhook for it, handed to
  `KvJobs::observe` or to `JobFeedback` (`KvJobs::feedback`: a bot
  listener of `status_updated` or an `EventSink<WebhookEvent>`), marks
  that recipient for 24 hours, and a re-run of the job skips them
  (`JobSummary::limited`) and sends everyone else; a `131049` the send
  returns marks them too. Settled jobs, markers and index pages expire
  after 30 days (`KvJobs::retention`): a job left unrun that long is no
  longer found. At most once, not exactly once: a runner that crashes
  after a recipient's marker and before its request leaves that
  recipient unsent, reported unknown. Reviewed for concurrency and crash
  safety before release: a runner failing between moving the due
  index's cursor and reading the minute again loses no job (the cursor
  keeps the minute's page versions, and every tick reads it again
  first); a due time already past is indexed under the current minute
  (a job due long ago no longer sends the next tick through every minute
  since); an unreadable marker is an outcome unknown, not a tick that
  fails for good; the lease is renewed while a long job's markers are
  read; and a send whose check preceded a cancel and a re-run is not
  made (the job is read again once its marker is in place). Five new store namespaces,
  `wa.bot.jobs`, `wa.bot.jobs.due`, `wa.bot.jobs.sent`,
  `wa.bot.jobs.message` and `wa.bot.jobs.limited`, pinned with their
  keys and records and pending the owner's confirmation before the first
  release (architecture.md § Stable identifiers). Opt-in: no existing
  API changed.
- **The job store is a trait** in `meta-whatsapp-bot` (roadmap B3b;
  design D29): `JobStore` puts every operation of the durable jobs
  behind one object-safe trait the `JobRunner` holds as an
  `Arc<dyn JobStore>`: scheduling, cancelling, re-running and reading
  jobs, the `131049` feedback (`JobStore::limit_message`, and
  `JobStore::observe` on top of it), and the runner's own steps
  (`claim_due`, which hands each claimed job, a `JobClaim`, to a
  `ClaimHandler`; `hold`, `check_run`; a recipient's marker,
  `recipient`, `mark_sending`, `mark_outcome`, `unmark`, and
  `limit_recipient`; `settle`, `retry`). Its rustdoc is the contract
  under concurrency: claims atomic under a lease, a claim checked on
  every write, markers created atomically and durably before the send
  and only their runner's to complete or remove, a "sending" nobody
  completed read as an outcome unknown, cancels winning or losing
  whole, the `131049` skip per job, each job handed over once a call.
  `KvJobs` is its default (same records, keys and namespaces: no data
  migration); `MemoryJobs` is a second implementation, in this process
  behind one mutex, independent of `KvStore`; `Arc<T>` forwards.
  `jobs::conformance::run` is the job suite as a reusable conformance
  suite (as `meta_whatsapp_adapters::store::conformance` is for
  `KvStore`): 24 checks, the B3 tests made store-independent plus each
  method on its own, with runners interleaved at every store call (two
  to five racing one job, four racing twenty) and a decorator that runs
  another runner at a chosen call. Both stores pass it, `KvJobs` also
  on a `KvStore` that yields at every call (so the races reach inside
  its compare-and-swaps), and runners on threads send each recipient
  once from either (`crates/meta-whatsapp-bot/tests/jobs.rs`). New:
  `JobStore`, `MemoryJobs`, `JobClaim`, `JobHalt`, `Holding`,
  `RecipientMark`, `SendRecord`, `ClaimHandler`,
  `JobRunner::builder_shared`, `JobFeedback::new` and
  `JobFeedback::shared`, `MemoryJobs::feedback`, `Job::into_scheduled`
  (the checks and the each-person-once rule every store applies),
  `JobState::is_settled`.
- **Thread control** (`meta_whatsapp_client::thread_control`, roadmap
  L15, parity row 139, from `conversation-routing/thread-control`):
  `client.thread_control(phone_number_id)` with `ThreadControl::pass`,
  `take` and `release`, each a `POST /{phone-number-id}/thread_control`
  with its `action`, answering `ThreadControlResponse` (`request_id`, to
  quote to support). A `Pass` goes to the escalation partner
  (`Pass::to_escalation_partner`, the default, sends no `control_pass`)
  or to a `TargetRole` (`Pass::to_role`: `ai_agent`, `ctwa`,
  `customer_service`, `escalation`, `marketing`, `utility`, and
  `Other(String)` for a later one), with `metadata` for the new owner's
  `control_passed` event; `take` (the escalation partner only) carries
  `metadata` too; `release` sends none (no event follows a release). The
  user is a `Recipient`: a phone number or `wa_id` as `to`, a BSUID as
  `recipient`. Checked before any request: exactly one non-empty
  identifier (`Recipient::PhoneAndUser` and groups are refused),
  `metadata` at most 2,000 characters
  (`thread_control::METADATA_MAX_CHARS`, Unicode scalar values), a
  non-empty target role. None of the three is replayed after a timeout.
  The `meta-whatsapp-rs-cms-inbox` skill's example now makes the pass
  before recording it.
- **Routing roles** (`meta_whatsapp_client::thread_control`, roadmap
  L15a, parity row 139, from `conversation-routing/routing-roles`):
  `ThreadControl::routing_roles()`, a `GET
  /{phone-number-id}/routing_roles`, answers `RoutingRoles`: the
  `roles` the caller's business holds on the number (`RoutingRole`:
  `calls`, `ctwa`, `customer_service`, `escalation`, `marketing`,
  `utility`, and `Other(String)` for any other value) and `is_standby`,
  its standby grant; `RoutingRoles::holds` tests one role. An empty
  `roles` is a success; a number without Conversation Routing is Meta's
  error `100` (`ErrorKind::InvalidParameter`). Both fields are required:
  a response without either fails to decode. A read, retried like any
  GET. Row 139 is done for the library.
- **A pacer shared by replicas** in `meta-whatsapp-bot` (roadmap B2b,
  parity row 89; for the service's broadcasts, M5k). Opt-in:
  `KvRateLimiter` (module `pacer`) is a `RateLimiter` whose per-number
  schedules are records in a `KvStore` (a typed store, no new port), so
  every replica on the same Redis or Postgres books each number's sends
  from one budget: `Pacer::new(KvRateLimiter::new(kv, Rate::DEFAULT))`.
  `TokenBucket` stays the default and is unchanged. A record holds the
  generic cell rate algorithm's due time, the slow-down (shared by every
  replica) and a raised rate, in a 49-byte layout whose first byte is
  its version (1), under the new namespace `wa.bot.pacer`
  (`PACER_NAMESPACE`; ephemeral; a stable identifier pending the owner's
  confirmation, docs/architecture.md § Stable identifiers), keyed by
  the SHA-256 of the length-prefixed phone number id
  (`KvRateLimiter::store_key`). A booking reads the record and writes it
  back with `compare_and_swap` on the version read; one that loses
  reads again after a jittered backoff (1 ms doubling to 64 ms), at
  most 8 times (`KvRateLimiter::contention`), then fails with
  `StorageError::Busy`. It fails closed: a store error, contention past
  the bound or a record of another version fails the booking, so
  nothing is sent (a broadcast ends `BroadcastEnd::LimiterFailed`). A
  record expires `KvRateLimiter::idle_expiry` (24 hours by default)
  after its last slot. The replicas' clocks are assumed synchronized
  (NTP): a skew between two lets up to `⌈skew × rate⌉` more sends into a
  one-second window, and the shared schedule never moves back. Settings
  as `TokenBucket`'s (`rate_for`, `set_rate`, `burst`, `adaptive`,
  `slow_down_factor`, `slow_down_spacing`, `recovery`) plus
  `KvRateLimiter::rate_of`, `KvRateLimiter::raise_rate` and
  `KvRateLimiter::with_timer`. A slot given back is reused only while
  it is the last booked by any replica (a new record's slot ids start
  at random, so a slot of a record deleted or expired since gives
  nothing back). Deleting a number's record (`KvRateLimiter::store_key`)
  resets it: the remedy for a record it cannot read (never
  overwritten), for slots a clock stepped forward booked, and for a
  raised rate to lower, at the cost of the slots booked.
- **`RateLimiter::raise_rate`** (`meta-whatsapp-bot`): raise a number's
  rate unless it is already at or above it, atomically, never lowering
  it; whether it rose. Defaults to raising nothing (`Ok(false)`), so
  existing limiters compile unchanged; `TokenBucket` raises it in this
  process, `KvRateLimiter` in the record, for every replica (checked
  against the record read, under the same compare-and-swap).
- **WABA administration** (`meta_whatsapp_client::waba`, roadmap L10b,
  parity rows 127 and 146–148, row 90's Meta side; the service's side is
  M5c4, M5j and M5k). Every one checked before any request, and every
  creation a `POST` never replayed after a timeout (only an error that
  proves Meta refused it is resent, `RetryPolicy`):
  - `Business::create_whatsapp_business_account(&NewWaba)`
    (`POST /{BUSINESS_ID}/whatsapp_business_accounts`: `name`,
    `primary_funding_id`, `purchase_order_number`, an ISO 4217
    `currency`, `timezone_id`, `business_type` as `WabaBusinessType`;
    the deprecated `on_behalf_of_business_id` is not offered), answering
    a `CreatedWaba` (`id`, `payment_account_id`). Partner-initiated
    creation is a Meta Business Suite flow: the page documents no API
    call for it.
  - `Business::system_user_access_token(&AppSecret,
    &SystemUserTokenRequest)` (`POST /{BUSINESS_ID}/system_user_access_tokens`):
    a client business's token, asked for with the partner's system user
    token. The `appsecret_proof` (hex HMAC-SHA256 of the token the request
    carries, the partner's, under the app secret) is computed here and sent in a form body with
    `fetch_only`, `system_user_id`, `scope`, `asset` (both
    comma-separated) and `set_token_expires_in_60_days`, never in the
    URL. The answer, a `SystemUserAccessToken`, holds an `AccessToken`
    (redacted in `Debug`); no error quotes the answer's body (one that
    does not decode, or a non-2xx one that is not Meta's error envelope),
    and a blank token is refused. A `fetch_only` request, read-only by Meta's
    page, is replayed as a read; a generation is not.
  - `Business::system_users` (and `_stream`; `SystemUser`,
    `SystemUserRole`): on the business portfolio, as the Marketing API's
    Business node documents the edge and the guide's prose says, not on
    the WABA its request prints (`manage-system-users`);
    `Waba::activities` and `Waba::solutions` (and `_stream`s, taking a
    `ListWabaRecords`; `WabaActivity` with `ActivityCategory` and the 51
    `ActivityEventType`s, `WabaSolution`, with `partners::solutions`'
    `SolutionStatus`, `PendingRequestStatus` and `SolutionApp`), and
    `Client::business_user(id).assigned_whatsapp_business_accounts`
    (and `_stream`, `ListAssignedWabas`; `BusinessUser`).
  - The billing currency or payment method migration
    (`pricing/change-billing-currency`):
    `Waba::set_payment_method_migration_intent(&PaymentMethodMigrationIntent)`
    answering a `MigrationStarted`, then
    `Client::payment_method_migration(id)`'s `status()` and
    `resume_migration()` (a `MigrationState`, `PaymentMigrationStatus`). The
    intent clones the WABA and the resume switches billing to the clone:
    two explicit calls no other call of the library makes.
  - `Client::message_history(id).events(&ListMessageHistoryEvents)` (and
    `_stream`): a message history entry's delivery events
    (`MessageHistoryEvent`, `DeliveryStatusOccurrence`, `DeliveryStatus`,
    `WebhookUpdateState`). Where the id comes from is documented nowhere.
  - Meta's campaign schedules: `Waba::schedules` (and `_stream`;
    `CampaignSchedule`, `ScheduleStatus`) and
    `Waba::create_schedule(&NewSchedule)` (`hsm_id`, `audience_id`,
    `waba_cs_id`, `name`, `description`, `delivery_time`), answering a
    `CreatedSchedule`.

  The new paged reads are in the enumeration of paged answers withheld
  from decode errors (`request::paging_withheld_tests`). Not wrapped:
  `GET /{BUSINESS_ID}/whatsapp_business_accounts` (the owned list is
  `owned_whatsapp_business_accounts`; its array filter's encoding is not
  shown).

- **Multi-Partner Solutions and migration intents**
  (`meta_whatsapp_client::partners`, roadmap L12, parity rows 144 and
  145, from `solution-providers/multi-partner-solutions`,
  `…/multi-partner-solution-embedded-creation`,
  `…/support/adding-waba-to-mps`,
  `…/support/migrating-wabas-among-solutions-via-meta-business-suite`
  and the `reference/whatsapp-business-solution/*`,
  `reference/application/*` and migration intent references).
  `Client::partner_solutions()` (`partners::solutions::PartnerSolutions`):
  `create(owner_app, &CreateSolution)` (`POST
  /{APP_ID}/whatsapp_business_solution`; a blank name, or `MESSAGING` on
  neither side, is refused first), `accept`, `reject`,
  `send_deactivation_request`, `accept_deactivation_request` and
  `reject_deactivation_request` (`POST /{SOLUTION_ID}/…`; the last two
  answer `None` for Meta's `{"success": true}` or the solution
  afterwards), `get(solution, fields)`, `partners`, `app_solutions`
  (`role`, `fields`, `limit` 1 to 100) and `connected_client_businesses`,
  each list with a `…_stream`, and `access_token(solution, business)`:
  an onboarded client's business token (`SolutionAccessToken`, an
  `AccessToken` and its `expires_at`), read with your system user token,
  from Meta's wrapped or bare answer. `Client::migration_intents()`
  (`partners::migration::MigrationIntents`): `create(waba, solution)`
  (`POST /{WABA_ID}/set_solution_migration_intent`, the client's
  business token) and `get(intent, fields)` (`MigrationIntentInfo`, with
  `is_accepted`). Core: `ids::SolutionId` (numeric, checked) and
  `ids::MigrationIntentId` (opaque). Every creation and state change is
  never replayed after a timeout or a server error. The business token
  never reaches `Debug`, and an answer that fails to decode keeps the
  body and serde's message out of the error, as does a non-2xx answer
  that is not Meta's error envelope. No call here accepts terms
  or signs an agreement; accepting or rejecting a solution cannot be
  undone, and a migration intent the client leaves unanswered for 90
  days is accepted for them (Meta's rule).
- **Call recording and transcription** (`meta_whatsapp_client::calling`,
  roadmap L14, parity row 135, from `calling/call-recording` and
  `calling/call-transcription`): the per-call `recording` and
  `transcription` objects of `connect` and `accept`, as
  `CallRecording` and `CallTranscription` (`status`, `purpose`,
  `announcement_language`; `enabled(purpose, language)` and
  `disabled()`). `ConnectCall` carries them (see Changed, breaking) with
  the setters `recording`, `transcription` and
  `biz_opaque_callback_data`; `Calling::accept_with(call_id, sdp_answer,
  &AcceptOptions)` carries them on an accept (`Calling::accept` is
  unchanged and sends neither). Off unless the caller sets them: no
  other call sends either object, and an unset one sends no key. Meta
  plays a recording or transcription announcement built from `purpose`
  to both participants before it starts; a participant who does not
  consent ends the call. Checked before any request: with `ENABLED`,
  `purpose` and `announcement_language` present and not blank
  (whitespace-only is blank), `purpose` at most 250 characters whatever
  the status (`calling::recording::PURPOSE_MAX_CHARS`, counted in
  Unicode scalar values), a given language not blank, each object on
  its own (Meta ignores the transcription's when both are enabled, but
  both pages require them);
  errors on `recording.<field>` or `transcription.<field>`. The list of
  announcement languages is not checked locally. Neither action is
  replayed after a timeout, as before. The results were already typed
  (`call_recording_available`, `call_transcription_available` in
  `meta-whatsapp-webhooks`) and download through the Media API.
- **Throughput upgrades, followed** in `meta-whatsapp-bot` (roadmap B2a,
  parity row 89), from `webhooks/reference/phone_number_quality_update`
  and `throughput` (read on 2026-10-30). Opt-in, off by default:
  `ThroughputUpgrades` (module `throughput`), given the `TokenBucket`
  the pacer shares (`Pacer::shared`) and a `NumberDirectory`, raises a
  number's rate to `Rate::HIGHER_THROUGHPUT` (`TokenBucket::set_rate`)
  when its `phone_number_quality_update` says `THROUGHPUT_UPGRADE`, so
  its sends go 1 ms apart instead of 12.5 ms. Wired in with
  `BotBuilder::follow_throughput_upgrades` (a listener of
  `phone_number_quality_updated`), or as an `EventSink<WebhookEvent>`
  without a bot. The webhook names the number by its WABA and display
  phone number, not its phone number id: the default directory,
  `KnownNumbers`, holds the numbers you register by both, comparing
  display numbers by their digits (`+1 555-078-3881` is `15550783881`).
  Only `THROUGHPUT_UPGRADE` changes a rate: `ONBOARDING`, `FLAGGED`, a
  value Meta adds later, or a number the directory does not know change
  none (Meta documents no downgrade event and no mapping from a level
  to a rate); an upgrade never lowers a rate, so one heard twice changes
  nothing. `ThroughputUpgrades::rate` sets another rate (below 1,000,
  for inbound headroom). In memory only: a restart or another replica is
  back at the configured rate, and Meta sends the webhook once per
  upgrade, so record the number `ThroughputUpgrades::observe` returns to
  set it at startup (`TokenBucket::rate_for`); no store namespace added.
  As the bot's listener it runs after the middleware (a middleware that
  stops the event stops the upgrade), and a failed directory goes to the
  bot's `ErrorHandler` (the default acknowledges it); as a sink, a failed
  directory is `SinkError::Delivery`, so Meta redelivers. The rate is
  checked and raised under the bucket's one lock, so a rate raised
  higher meanwhile is never lowered.
- **Rich replies** in `meta-whatsapp-bot` (roadmap B1c, parity row 17,
  now done in the library), from `messages/image-messages`,
  `messages/interactive-reply-buttons-messages`,
  `messages/interactive-list-messages` and
  `catalogs/interactive-product-carousel-messages` (read on 2026-10-30).
  `Ctx::reply_rich` sends a `rich::RichReply` of parts, in order, one
  message each, the first quoting the received message:
  `RichReply::markdown` as text messages through the bot's
  `MarkdownRenderer`; `RichReply::image` and `image_with_caption` as an
  image message by link, which must pass the renderer's URL rule and be
  an absolute `http` or `https` URL with a host (a `javascript:`,
  `data:`, relative, `mailto:` or `tel:` link is refused, as is one with
  a user name or password, and the refusal does not repeat it);
  `RichReply::suggestions` as reply buttons
  up to `rich::BUTTONS_MAX` (3) and as a one-section list from 4 to
  `rich::SUGGESTIONS_MAX` (10), its button and section titled
  `rich::LIST_BUTTON` (`Options`) unless `RichReply::list_button`;
  `RichReply::products` as a product carousel (2 to 10 `ProductCard`s
  of one catalog). Buttons, lists and carousels take as their body the
  last message of the Markdown part right before them (cut first past
  1024 characters for buttons and carousels); without one the reply is
  refused. `Suggestion::new(id, title)` sends its id;
  `Suggestion::command(path, title)` sends the first `Command::payload`
  of that command or subcommand, so a tap runs it, and is refused when
  it has none; `Suggestion::description` shows in lists. Every message
  is the client's own builder (`ReplyButtons`, `ListMessage`,
  `ProductCarousel`, `Image`) and is checked with
  `OutboundMessage::validate` before the first send, so a part over a
  limit sends nothing; a failed send stops the reply, as an
  `Error::Step` naming it (`rich::STEP_TEXT`, `STEP_IMAGE`,
  `STEP_BUTTONS`, `STEP_LIST`, `STEP_PRODUCTS`), the parts before it
  sent and never resent. `RichReply::to_messages` builds the messages
  without sending them.
- **A typed Flow JSON model and builder**
  (`meta_whatsapp_client::flows::flow_json`, roadmap L18, parity row 63),
  from `flows/guides/flowjson`, `flows/guides/components`,
  `flows/guides/media_upload` and the static validation errors of
  `flows/reference/error-codes` (read on 2026-10-28). `FlowJson`
  (`version`, `data_api_version`, `routing_model`, `data_channel_uri`,
  `screens`) holds `Screen`s (`id`, `title`, `terminal`, `success`,
  `data`, `refresh_on_back`, `sensitive`, `layout`), whose `Layout` holds
  `Component`s, a tagged enum by `type` with one struct per documented
  component (the text components and `RichText`, `TextInput`,
  `TextArea`, `CheckboxGroup`, `RadioButtonsGroup`, `Dropdown`,
  `ChipsSelector`, `Footer`, `OptIn`, `EmbeddedLink`, `DatePicker`,
  `CalendarPicker`, `Image`, `ImageCarousel`, `If`, `Switch`,
  `NavigationList`, `PhotoPicker`, `DocumentPicker`, `Form`); an `Action`
  is tagged by `name` (`navigate`, `complete`, `data_exchange`,
  `update_data`, `open_url`); a screen's data model is `DataField`s. A
  property that may be bound to data is a `Dynamic<T>` (a value, or an
  `${data.…}`/`${form.…}`/`${screen.…}` reference or a backticked
  expression, kept verbatim); string properties hold a reference as
  their value (`data_ref`, `form_ref`, `screen_data_ref`,
  `screen_form_ref`). Lossless for what it parses: an unknown component
  or action is `Unknown { raw }`, every struct keeps unknown properties
  in a flattened `extra`, so a parsed Flow JSON serializes back to the
  same JSON value (an explicit `null` on an optional property of the
  document, a screen or a data field reads as absent: Flows refuse
  `null`). A component or action whose known tag does not fit
  its struct (a property of another type, a required one missing, a
  `null`) is `Unknown { raw }` too, verbatim, rather than failing the
  document: a changed Meta shape must never break parsing, and the docs
  disagree on some (`RadioButtonsGroup`'s `init-value`, a string in one
  table and a list in another, is `OneOrMany`, either). The document's
  skeleton (`version`, `screens`, the screens' properties and `layout`,
  a layout's `type` and `children`) stays strict.
  `FlowJson::builder(version)` (`route`, `screen`, `build`) with
  `Screen::new(id)` (`child`, `data_field`, …) and each component's
  `new` and setters; `build` and `FlowJson::validate` check the limits
  the docs give (version format; 1 to 100 screens; screen ids of letters
  and underscores, unique, not `SUCCESS`; a terminal screen, with a
  `Footer`; `success` only on terminal screens; the routing model's
  screens, self and backward routes and 10 branches; `refresh_on_back`,
  `data_exchange` and a routing model tied to `data_api_version`; 50
  components and the per-screen maxima of `Footer`, `EmbeddedLink`,
  `Image`, `OptIn`, `NavigationList`, `ImageCarousel` and the media
  pickers; each component's character and option limits; `If` and
  `Switch` branch rules; `NavigationList` placement; actions' targets,
  screens and versions), the first failure a `ValidationError` whose
  `field` is a path from the root (`screens[0].layout.children[1].label`).
  `CreateFlow::flow_json_typed(&FlowJson)` and
  `Flow::upload_flow_json_typed(&FlowJson)` validate and send it; the
  raw-JSON calls stay, and `FlowJson::to_json_string` feeds them a
  document the local checks refuse. Every JSON example of those pages is
  a fixture (`crates/meta-whatsapp-client/tests/fixtures/flows/flow_json/`)
  that round-trips as the same JSON value with nothing left unmodelled;
  four come out of the builder identical.
- **Subcommands and flags** in `meta-whatsapp-bot` (roadmap B1b,
  parity row 85, now done in the library). `Command::subcommand` nests
  a command one level: `/order status 42` runs `status` with `42` as its
  only argument (`Invocation::subcommand` names it;
  `Invocation::with_subcommand` builds one), and `/order` alone,
  `/order 42` or a quoted `/order "status"` run the parent. A
  subcommand has its own aliases, usage, description, payloads, flags,
  scope and owner guards and cooldown; the parent's scope and
  owner-only apply to it too, its cooldown does not. A subcommand's
  cooldown is kept in `wa.bot.cooldown` under the same digest over its
  path (`order status`), so no existing key changes. Flags:
  `Command::flag` declares `--name` (`--name=value` for a value; the
  value may be quoted, `--name=` is the empty value), read with
  `Args::has_flag`, `Args::flag` (the last value) and `Args::flags`
  (every one, in order, as `Flag`); `--` ends the flags, a word quoted
  from its start (`"--limit=5"`) stays a positional argument, and an em
  dash reads as `--` (phone keyboards type one for two hyphens). No short
  `-n` and no space-separated `--limit 5`. Only a command that declares
  a flag (or takes any, `Command::pass_unknown_flags`) reads flags, each
  command and subcommand by its own set: one that declares none reads
  every word as a positional argument, as before, so `/say --hi there`
  still runs with `--hi` and `there`, and nothing changes for existing
  commands (`Args::parse` reads no flags; `Args::parse_with_flags`
  does). A command that declares flags, typed with one it does not
  declare, is refused (`Refusal::UnknownFlag`, checked after the owner
  guard and before the cooldown; `ReplyRefusals` answers with the usage
  hint and the flags it takes) unless `Command::pass_unknown_flags`.
  `CommandInfo` gains `subcommands`, `flags` and `pass_unknown_flags`;
  `CategoryHelp` writes a line per visible subcommand under its command.
  `BotBuilder::build` refuses nested subcommands, a subcommand word
  taken twice under one command, and a flag declared twice or that
  cannot be typed. Guide: [docs/guides/bots.md](docs/guides/bots.md)
  § 1; skill: `meta-whatsapp-rs-bot` (example `order_command`).
- **Catalog and product reads** (`meta_whatsapp_client::commerce`,
  roadmap L17, parity row 103), through Meta's Catalog API, whose pages
  sit outside the WhatsApp docs (read on 2026-10-27).
  `Waba::product_catalogs(fields)` reads the catalog connected to a WABA
  (`GET /{WABA_ID}/product_catalogs`). `Client::catalog(id)` gives a
  `Catalog`: `get(fields)` (`GET /{product_catalog_id}`, a
  `CatalogInfo`), `products(&ListProducts)` and
  `product_sets(&ListProductSets)`, one `Page` each, and their
  `products_stream` and `product_sets_stream`, which follow
  `paging.cursors.after` until a page comes without `next` (an empty
  page with `next` is crossed) and refuse a query that carries a cursor.
  `Client::product_set(id)` gives a `ProductSet` (`get`, a
  `ProductSetInfo`; `products(&ListSetProducts)` and `products_stream`),
  and `Client::product(id)` a `Product` (`get`, a `ProductInfo`).
  `ListProducts` and `ListSetProducts` share `ProductFilters` (`fields`,
  a JSON `filter` rule sent JSON-encoded, `error_priority`,
  `error_type`, `bulk_pagination`, `summary`, `limit`);
  `ListProducts` adds `return_only_approved_products`, and
  `ListProductSets` takes `ancestor_id`, `has_children`, `parent_id`
  and `retailer_id`. `ProductInfo` types the fields a WhatsApp
  integrator needs (`retailer_id`, `name`, `price` and `sale_price` as
  Meta's strings, `availability`, `condition`, `review_status`,
  `visibility`, `errors`, …) and keeps any other field requested in
  `other`; its enums keep unknown values in `Other`. Every id in a path
  (catalog, product set, product item, WABA, and the `ancestor_id` and
  `parent_id` filters) is checked as digits before any request. New ids
  `meta_whatsapp_core::ids::ProductItemId` and `ProductSetId`
  (re-exported by `commerce`), numeric ids checked when built (see
  Changed: numeric ids, L20c). A read whose body does not decode keeps
  the body out of the error, as does a page any stream fetches
  (`GraphRequest::paginate`): Meta's `paging.next` links can carry
  the access token. Catalog writes, and connecting a catalog to a
  WABA, are not wrapped.
- **Payload encryption, connection status and webhook URL on a number**
  (`meta_whatsapp_client::phone_numbers`, roadmap L26, parity row 156):
  `PhoneNumber::enable_payload_encryption(&ClientEncryptionKey)` sends
  `{"payload_encryption": {"status": "enabled", "client_encryption_key":
  …}}` to `POST /{PHONE_NUMBER_ID}/settings`, and
  `disable_payload_encryption()` the status alone; `settings()` now
  reads the `payload_encryption` answer as a `PayloadEncryption`
  (`status`, an `Option<PayloadEncryptionStatus>`, so that an answer
  without it still parses, local storage included;
  `client_encryption_key_fingerprint`; `cloud_encryption_key`, a
  `CloudEncryptionKey`), and a `settings()` answer that fails to decode
  gives an `Error::Decode` whose body snippet and message are withheld.
  `ClientEncryptionKey::new` refuses an empty or non-base64 key (the
  standard alphabet, strictly), and an obvious private key (a PEM
  `PRIVATE KEY` block, or DER opening with a private key's version
  `INTEGER`: PKCS#1, PKCS#8, SEC1), with an `Error::Validation` that
  does not echo it; the key has no `Display` or `Serialize`, and its
  `Debug`, like `CloudEncryptionKey`'s (which has no `Display` either),
  shows only a length. `set_connection_status(&ConnectionStatus)` (the
  schema's eleven values, unknown ones kept in `Other`) and
  `set_webhook_url(url)` (an absolute `https` URI without user info or
  a fragment, with no whitespace or control character, sent exactly as
  given; checked before any request) post the number's own
  `connection_status` and `webhook_url` fields, one per call. These
  four setters are **not replayed after a timeout** (or any error that
  may have reached Meta), unlike the other values set on a number: only
  what Meta provably refused (`Error::may_resend`: a throttle,
  maintenance) is retried; after an `Err`, read `settings()` back before
  enabling or disabling encryption again.
  Meta documents all of them by schema only, without an example: the
  bodies follow the schemas, and the module docs list what the pages
  leave out (the key's format, how the fingerprint is computed, what the
  cloud key is, which connection statuses a business may set and to
  what effect, how `webhook_url` relates to the callback override).

- **A check for a blank verify token** (`meta_whatsapp_webhooks`, roadmap
  L20d, decided as OPEN_QUESTIONS #16, now closed):
  `WebhookHandler::check()` returns a `ConfigError` when the handler's
  verify token is blank (empty, or only whitespace: the test
  `verify_subscription` already applied, now one shared predicate), so a
  startup can stop on it instead of answering `403` to Meta's
  verification later. The builder stays infallible and nothing runs the
  check for you. The error's text is fixed and names no part of the
  token; the handshake's constant-time comparison is unchanged, and its
  blank-token error now carries the same text. The `cms_inbox` example's
  `app` runs it, as do the webhooks guide, the CMS inbox guide, the
  README, the `meta-whatsapp-rs-webhook-endpoint` skill (whose
  example drops its own blank test for it) and the
  `meta-whatsapp-rs-bot` skill and bots guide. The service does not need
  it: its configuration refuses a blank `WA_VERIFY_TOKEN` before a
  handler exists.

- **Template archiving and template groups**
  (`meta_whatsapp_client::templates`, roadmap L23, partly; parity rows
  101 and 153): `Templates::archive` and `unarchive`
  (`POST /{WABA_ID}/message_templates/archive` and `…/unarchive`,
  `templates/template-archival`) take 1 to 100 template ids, each digits
  only, and return `ArchiveResult` / `UnarchiveResult`, the ids done and
  a reason for each that failed (a partial failure is not an error;
  ids written as numbers, `null`, and no failures written as `[]` parse
  too, so a call that took effect is not reported as an error).
  `Templates::create_group` (`POST /{WABA_ID}/template_groups`),
  `get_group`, `update_group` and `delete_group`
  (`GET`, `POST`, `DELETE /{TEMPLATE_GROUP_ID}`, `templates/template-groups`)
  take `TemplateGroupCreate` / `TemplateGroupUpdate`, whose template ids
  are written as JSON integers as Meta's examples are, and return
  `TemplateGroupCreated` and `TemplateGroup` (with its WABA and the first
  page of its templates). A group id that is not digits, a blank or
  over-long name (256 characters), an over-long description (512) or a
  template id that is not an integer is an `Error::Validation` before any
  request; the POSTs are not replayed on timeouts. Archive and
  unarchive are sent to the Graph endpoint, while Meta's page prints
  them on `https://api.facebook.com/` with no version; a probe on
  2026-10-26 (a template id that does not exist) got the same answer
  from both hosts, where an edge that does not exist gets Graph's
  `2500` "Unknown path components", so Graph routes them. Not wrapped,
  because
  no page documents them: the list of a WABA's groups
  (`GET /{WABA_ID}/template_groups`, in Meta's changelog only) and the
  pages after the first of a group's templates.

- **A code-less `OnboardingRequest` for `resume`**
  (`meta_whatsapp_client::embedded_signup`, roadmap L4, decided as
  OPEN_QUESTIONS #10, now closed): `OnboardingRequest::for_resume(session)`
  builds the request `EmbeddedSignup::resume` takes from the session info
  saved when onboarding failed after `store_token` (`SessionInfo` is
  `Serialize`), with no authorization code, so a new process resumes
  without the placeholder code it needed before. `onboard` and
  `onboard_with_approval` refuse a request without a code with a
  `ValidationError` on `code`, before any request and before the
  approval runs. `OnboardingRequest::new` and `from_event` are
  unchanged; the public field `OnboardingRequest::code` is now an
  `Option<SignupCode>` (`Some` from those two constructors), which code
  reading the field directly sees.

- **The service core's conformance suites** (roadmap S3, parity row
  112; `meta-whatsapp-server-core`, feature `conformance`, and
  `meta-whatsapp-server`'s tests): `meta_whatsapp_server_core::conformance`
  is the executable definition of the ports' contracts, run over a
  `Backend`, as `meta_whatsapp_adapters::store::conformance` is for a
  `KvStore`. `conformance::run(fresh)` takes a factory of empty
  backends and runs each suite on one of its own: `records` (tenants,
  keys, bindings, idempotency keys, S2's referential rules, byte
  order), `outbox` (streams, pages, dedup and its window, filters,
  purges), `invariants` (what crosses ports: every accessor hands out
  the same data, deleting a tenant purges its stream, the `RouteGuard`
  cases, and a new case: each tenant's inserts, from eight writers at
  once, commit in sequence order for a poller following `next_after`),
  `capabilities` (SR-L2, the `failed` race, M1, through the core's
  `Authorizer`) and `races` (S2's races, with a `races::Report` of how
  their rounds ended). Each case is public, takes a `&dyn Backend`, and
  panics on a broken contract. The suites moved out of the service's
  `tests/common/` (`store_suite`, `events_suite`, `backend_suite`,
  `capability_suite`, `race_suite`), whose bodies they keep; the memory
  backend runs the whole of it in `tests/store.rs`, the Postgres one in
  `tests/live_postgres.rs` (`live_postgres_backend_passes_the_conformance_suite`,
  a schema per suite). Three tests show what it refuses: a backend whose
  `kv()` is a new store on each call fails the same-data case and the
  whole suite; an outbox that ignores the route guard fails the guard's
  cases and `invariants::run`, which closes S2's security review's L4
  (a third-party outbox that ignores the guard failed open, and no
  suite could tell); and an outbox that drops the guard's date, drops
  it for a number's guard, or reads it a second late fails the whole
  suite on the guard case of its own. The feature brings
  the library's `testing` feature (`ScriptedTransport`, for the
  capabilities' Graph client) and tokio's macros; `just features`
  checks the crate with it alone.

- **`ErrorKind::SampleTemplateNotAllowed`** (`meta_whatsapp_core`, named
  `sample_template_not_allowed`): Graph's `131058`, "Hello World templates
  can only be sent from the Public Test Numbers", which Meta answers to
  its sample template `hello_world` sent from any other number. It
  classified as `Unknown` before. Not retryable; nothing was sent. The
  service answers it as `422 sample_template_not_allowed` (design §5.2;
  an addition to `openapi/v1.json`'s `ErrorCode`).

- **The Messaging Account a send bills** (`meta_whatsapp_client::messages`,
  roadmap L16a, parity row 140): Meta's account model evolution is
  generally available from H2 2026. A WABA's id now names its Messaging
  Account (templates, billing, webhook subscriptions) and its numbers
  move under a WhatsApp account (WAAC); one number can belong to several
  Messaging Accounts. `OutboundMessage::messaging_account_id` (a
  `WabaId`: a Messaging Account's id is a WABA id) sends
  `messaging_account_id` in the body, which Meta requires when the
  access token can send from several Messaging Accounts on the number,
  from its phase 2 (H1 2027). An id that is not ASCII digits is refused before any request
  (`Error::Validation` on `messaging_account_id`); unset, nothing is sent,
  and Meta's deprecated alias `paid_messaging_account_id` is never sent.
  **Breaking** for code that builds `OutboundMessage` as a struct literal
  (its fields are public); the constructors are unchanged. The
  `send_message` example reads `WA_MESSAGING_ACCOUNT_ID`. The service's
  rule for a number under several Messaging Accounts is design D37 (one
  binding per number; its sends will name it, M5c5); keying numbers by
  Messaging Account is left to the owner (OPEN_QUESTIONS #46).

- **The parent BSUID accounts API** (`meta_whatsapp_client::waba`,
  roadmap L10a, parity row 152; the service's side is M5c4):
  `Business::parent_bsuid_account` sends
  `GET https://api.facebook.com/{BUSINESS_ID}/parent-bsuid-accounts` with
  the client's token (behind a Graph proxy too) and returns a
  `ParentBsuidAccount` (`parent_bsuid_account_id`, a string: core has no
  id type for it; `enrolled_business_portfolios`, `BusinessId`s). A
  business id that is not ASCII digits is refused before any request
  (`Error::Validation` on `business_id`); replayed on transient errors as
  every `GET` is. What Meta answers for a portfolio that is not enrolled
  is not documented: without `parent_bsuid_account_id` it is a decode
  error. The host is outside Graph: see Security, "Credential allow list
  widened, for one URL". Decided by the coordinator on 2026-09-27 (owner's
  delegation; each with its swap in `docs/architecture.md` § Credentials
  never leave Meta): the rules do not follow a configured Graph proxy; the
  business id is ASCII digits; an exact rule allows no query, fragment or
  user info; the account id is a `String`, required, and the portfolio
  list defaults to empty; the media host's rule is unchanged.
- **`ReqwestTransport::with_clients(plain, credentialed)` and
  `credential_redirect_policy()`** (`meta_whatsapp_adapters::http`,
  additive; found reviewing L10a). For integrators who build their own
  `reqwest::Client`s (a proxy set in code, mTLS, custom roots): the
  credentialed client sends every request that carries a credential, the
  plain one every other, as the stock transport does with its own two.
  `credential_redirect_policy()` is the stock transport's policy for the
  first (see Security, "Credentials no longer follow a redirect that
  keeps them"); the rustdoc says the credentialed client must be built
  with it or with `Policy::none()`, since the transport cannot check or
  change a built client's policy. `with_client(client)` is **deprecated**:
  it sends every request through that one client, and reqwest follows a
  redirect inside `execute`, before the transport sees a response, so the
  transport cannot keep the token off a second hop that client's own
  policy follows. It still works; its rustdoc and the deprecation note
  point to `with_clients`.
- **`StorageError::Busy`** (meta-whatsapp-core; the enum is
  `#[non_exhaustive]`, so this is additive): contention, reported by a
  storage adapter that gave up waiting for another writer (a lock wait
  past its timeout, a write conflict, a transaction it had to abort) and
  did nothing. `StorageError::is_busy` asks it; `Error::is_retryable` is
  `true` for it (and stays `false` for every other storage error);
  `may_have_been_sent` stays `false`. The service's Postgres backend
  reports its lock timeouts, serialization failures and deadlocks this
  way (roadmap S2).
- **`TokenVault::get_versioned`, `get_by_phone_number_versioned` and
  `delete_if_unchanged`**, with `TokenVersion` (meta-whatsapp-client,
  additive): a token and the version of the vault record it was read from
  (after a read-time re-encryption, the record's new version), and a
  delete, by compare-and-swap, of that record only: a token stored since
  (the WABA connected again) or a record re-encrypted since is never
  deleted. The service's disconnection uses it (roadmap S2, SR-L2 below).
  A record stored for the WABA while the delete unlinks its numbers
  keeps the index entries of the numbers it lists: they are linked again
  where none is (S2's security review, L2; the stored format is
  unchanged). `TokenVault::store_versioned` (additive) is `store`, and
  the version of the record it wrote: what a connection that finds its
  binding moved while it stored takes back with `delete_if_unchanged`,
  never deleting a token stored after it (the service's attach).
- **Phone number calls of roadmap L9** (`meta_whatsapp_client::phone_numbers`,
  parity rows 66, 129–133 and 151; the service's side is M5c3):
  - the business username: `PhoneNumber::set_username` (with
    `TransferAction`, `NoTransfer` or `ForceTransfer`; the documented
    format checked first by `validate_username`; never replayed after a
    timeout), `username` (a `BusinessUsername`, its status a
    `BusinessUsernameStatus`), `username_suggestions` (the reserved
    names, flattened) and `delete_username`;
  - `PhoneNumber::delete_contact_book_entry(&UserId)`: erases one entry
    of the business portfolio's contact book at Meta, which cannot be
    undone. An explicit call that nothing else in the library makes (a
    facade test, `tests/contact_book.rs`, scans the library crates'
    sources for its path and its callers, with an allow-list of callers
    that starts empty; the service's crates are not scanned); anything
    but a standard BSUID (`UserId::is_bsuid`), parent BSUIDs and phone
    numbers included, is refused before any request. Returns whether an
    entry existed;
  - `UserId::is_bsuid` in `meta-whatsapp-core`: whether an id has the
    standard BSUID shape Meta documents (a parent BSUID has not), the one
    copy of that rule, so an erasure can pick the BSUIDs out of
    `Inbox::identities` and skip the rest instead of stopping at the
    first phone number;
  - fields of the number's own `POST`: `set_search_visibility`
    (`SearchVisibility`), `set_security_notifications` and
    `set_notify_user_change_number` (`whatsapp_business_api_data`), one
    field per call, replayed on transient errors (a value is set);
  - the Official Business Account: `official_business_account` (the
    guide's field; `ObaStatus` has the guide's `NOT_STARTED` and the
    reference's values) and `request_official_business_account`
    (`ObaApplication`, 5 to 10 supporting links when given; an
    application to Meta, explicit, never automatic; never replayed after
    a timeout, only when Meta refused it before processing it
    (`Error::may_resend`); a `success: false` answer is an error);
  - business compliance information (India): `business_compliance_info`
    and `set_business_compliance_info` (`ComplianceInfoUpdate`,
    `BusinessEntityType`, `GrievanceOfficer`, `CustomerCare`; the page's
    rules checked first: the name's length, `entity_type_custom` exactly
    with `OTHER`, `is_registered` only with `OTHER` or `PARTNERSHIP`, the
    required contacts, the emails under 128 characters);
  - health status: `PhoneNumber::health_status` and
    `waba::Waba::health_status`, and `health_status` on `PhoneNumberInfo`
    and `WabaInfo` (with `official_business_account` on `PhoneNumberInfo`),
    all one `common::HealthStatus` (below, Changed), whose five types
    (`HealthStatus`, `HealthEntity`, `HealthEntityType`, `HealthState`,
    `HealthError`) `phone_numbers`, `waba` and `templates` all re-export.
    Meta documents no `health_status` on the business node:
    `HealthStatus::entity` finds the business's `BUSINESS` entry;
  - bot details: `Client::waba_bot(id).get(fields)` (`WabaBot`,
    `WabaBotInfo`), with a new id type, `meta_whatsapp_core::ids::WabaBotId`.

  Pages without examples (the number's `POST` fields, compliance
  information, bot details) are typed from their schemas, as the module
  docs say. Not offered: withdrawing an Official Business Account
  application (no documented field), and, until roadmap L26 (above), the
  payload-encryption settings and the number's `connection_status` and
  `webhook_url`.
  The username errors `147001`–`147005` are `ErrorKind::Unknown` for
  now.
- **Window events, thread ownership and identity links in the CMS inbox**
  (roadmap L7; `OPEN_QUESTIONS.md` #32, #44), on L5's port:
  - `InboxSink` records the calls that reopen the 24-hour window
    (`calling/pricing`: a `USER_INITIATED` `connect`, `call_created` or
    `terminate`; a call status `ACCEPTED`; a picked-up
    `BUSINESS_INITIATED` call's `terminate`) and the customer's messages
    seen in standby as window events, never as messages;
    `Inbox::window` opens from the latest of them and the last inbound
    message.
  - Conversation Routing: `InboxSink` records ownership from the
    handovers (`control_passed`, `control_taken`), under the
    conversation the handover's phone number leads to (the identity
    links, else a synced contact's BSUID, else the phone number), and
    from standby copies; `Inbox::thread_owner` derives this app (a
    later message on `messages`) and idle (24 hours without the
    customer, `Inbox::THREAD_IDLE_AFTER`); `Inbox::record_release`
    records this app's own `release`, and `Inbox::record_thread_owner`
    its own `pass` or `take` (no webhook reports either to it).
    `Inbox::send` refuses a service message locally while another app
    owns the thread (`ValidationError::thread_owned_elsewhere()`, kind
    `ErrorKind::ThreadOwnedElsewhere`, below; the helper
    `inbox::is_thread_owned_elsewhere` looks through `Error::Step`);
    templates and Direct Send `utility` and `authentication` need no
    ownership. A standby copy's
    record is dated 1 ms before the copy, so it never overrides a
    handover of its second, even when two replicas race; a customer's
    answer to a call permission request does not make this app the
    owner (`conversation-routing/calling-webhooks`: Meta sends it to the
    Incoming Call primary and the standby partners, and it "does not
    change thread ownership").
  - `inbox::ReplyChecks` (`ReplyChecks::ALL`, `ReplyChecks::NONE`) and
    `Inbox::with_reply_checks`: the caller's explicit override of each
    local check (the window, its trust in a handover, the owner), per
    inbox. The trust (`ReplyChecks::trust_handover`, on by default):
    after a handover to this app newer than the customer's last
    recorded message, the window check lets Meta decide, until that
    message or 24 hours after the handover (an app without standby
    copies never saw the customer's messages to the previous owner;
    `OPEN_QUESTIONS.md` #44). This app's own
    `Inbox::record_thread_owner(.., ThreadOwner::ThisApp, ..)` counts as
    such a handover (the store keeps no source), also after a take of an
    idle thread. `Inbox::check_reply` runs `reply`'s checks without
    sending.
  - Every recording is a switch, and the rules are public:
    `InboxSink::with_recording(RecordingSwitches)` (calls, standby,
    handovers, identity links; all on by default: a switch off means
    you record that kind yourself), `inbox::call_window`,
    `inbox::call_key`, `inbox::call_status_key`, `inbox::handover_key`
    (with `inbox::MAX_LINK_STEPS`), and `Inbox::with_thread_idle_after`
    for the idle timeout.
  - Identity links (`ConversationStore::link_identity`): a phone number
    to the BSUID an inbound message carries with it, a previous BSUID
    and the update's `wa_id` to the current one (`user_id_update`), a
    number change's old identity to the new one (`system` messages);
    never an empty value, one with U+0000, or a value to itself, always
    on the business number the event arrived on. `Inbox::identities`,
    and so an erasure, now reach a customer's thread keyed by their
    phone number from before BSUIDs.
  - `ErrorKind::ThreadOwnedElsewhere` (`thread_owned_elsewhere`), with
    `ValidationError::THREAD_OWNER`, `ValidationError::thread_owned_elsewhere`
    and `ValidationError::is_thread_owned_elsewhere`: the inbox's
    ownership refusal has a kind of its own, like the window's, though
    no Graph code maps to it yet (Meta documents none). The service
    answers it `409 thread_owned_elsewhere` (a new `ErrorCode` value in
    `openapi/v1.json`, additive), and so does the `cms_inbox` example.
  - `just test-live` also runs the facade's live tests
    (`crates/meta-whatsapp-rs/tests/inbox_events.rs` on Postgres),
    filtered by `live_postgres_`.
- **meta-whatsapp-bot**, a bot framework over Cloud API webhooks
  (roadmap B1), re-exported as `meta_whatsapp_rs::bot` behind the
  facade's new `bot` feature (off by default, in `full`). A `Bot` is an
  `EventSink<WebhookEvent>` behind `WebhookHandler` that takes each event
  through, in order: the ban check (a banned sender's message stops
  there: no middleware, read receipt or typing indicator); the command
  match (configurable prefixes, names and aliases compared as the
  parser normalizes them, case-insensitive by default, whitespace-split
  arguments with quoted strings; image and video captions, unless
  `BotBuilder::commands_from_captions(false)`; reply buttons, list rows
  and template quick-reply buttons whose id is a registered payload; a
  name no command has is kept for an unknown-command handler); the
  middleware, which see the match (`Logging`, which logs kinds and
  durations but never content, senders or error text, and `MarkRead`, a
  read receipt with an optional typing indicator); then the command's
  guards (private-only and group-only, owner-only, and per-user
  cooldowns kept in the `KvStore` under `wa.bot.cooldown`, checked last
  and told once per period) and its handler, else the listeners
  (received messages, one message type, an event kind checked against
  `WebhookEvent::KINDS`, or everything). Senders are keyed by BSUID
  first; replies quote the message and go to the group, the BSUID or
  `+<wa_id>`; `Ctx::react` reacts. Plugins are compiled in
  (`Plugin::setup`, `Plugin::on_unload` at `Bot::unload`; no hot
  reload), each with a category for the generated help (`/help`, with
  usage hints; its name, description, format and default category
  configurable); `Bot::sync_command_menu` publishes the visible commands
  as Meta's command menu within the client's limits.
  `Ctx::reply_markdown` converts Markdown to WhatsApp formatting and
  splits it into messages of at most 4096 UTF-16 code units between
  blocks, never inside a code block that fits. A table is padded
  columns while a padded row fits 60 characters, else one
  `header: value` line per cell, and either only while it is at most
  twice the table's unpadded rows or one message, else those rows
  (`Renderer::table_max_width`, `Renderer::table_max_growth`): one wide
  cell cannot multiply the messages a reply sends. The parser, access
  list, cooldown store, refusals, error handling, outbound, Markdown
  rules and help format are traits with defaults (`CommandParser`,
  `AccessPolicy`, `Cooldowns`, `Refusals`, `ErrorHandler`, `Outbound`,
  `MarkdownRenderer`, `HelpFormatter`), each also accepted as an `Arc`;
  the `async_trait` attribute is re-exported. A handler's error is
  logged and acknowledged by default (`LogErrors`; `PropagateErrors`
  lets Meta redeliver); after `Bot::unload`, events fail with
  `SinkError::Closed`. The cooldown namespaces are stable identifiers
  (docs/architecture.md § Stable identifiers). New dependency:
  `pulldown-cmark` 0.13 (MIT, no default features). Guide:
  [docs/guides/bots.md](docs/guides/bots.md); skill:
  `meta-whatsapp-rs-bot`. Not yet: subcommands and flags, rich replies
  beyond text, scheduling and auto-delete (roadmap B1b, B1c, B3, B4);
  paced broadcasts are the next entry.
- **Paced broadcasts** in `meta-whatsapp-bot` (roadmap B2): a
  `Broadcast` sends one message (`BroadcastBuilder::content`) or one per
  recipient (`BroadcastBuilder::compose`) from one business number
  through an `Outbound`, each send, retries included, after a slot of
  the number's `Pacer`, up to 32 in flight (`BroadcastBuilder::concurrency`).
  Each person once by default: a recipient listed again (the same phone
  number by its digits, BSUID or group) is `SendOutcome::Duplicate`, not
  sent to again (`BroadcastBuilder::dedupe(false)` sends the list as
  given). `run` returns a `BroadcastReport` (per recipient, with its
  `index`: `SendOutcome::Sent`, `SendOutcome::Failed`,
  `SendOutcome::Skipped` (with the `RecipientReport::last_error` of a
  retry that never came) or `SendOutcome::Duplicate`, the attempts; the
  counts, `BroadcastProgress`; how the run ended, `BroadcastEnd`:
  completed, cancelled, stopped by the policy, or stopped because the
  rate limiter or the sink failed), or hands each line to a
  `ReportSink` as it settles (`BroadcastBuilder::report_to`, a
  `tokio::sync::mpsc::Sender` among them; a sink that fails stops the
  run) so memory does not grow with the lines; a `BroadcastHandle` gives
  `progress` and `cancel` (no send starts after it, the slots waited for
  go back, sends in flight finish). The pacer is three traits with
  defaults: `RateLimiter` (`TokenBucket`: per number, in this process,
  evenly spaced so no one-second window holds more than the rate;
  `Rate::DEFAULT` 80 a second, `Rate::HIGHER_THROUGHPUT` 1,000 and
  `Rate::BUSINESS_APP` 20, from Meta's `throughput` page; per-number
  rates, set while running too (`TokenBucket::set_rate`), a burst, and a
  slow-down on throttling whose factor, spacing and recovery are
  settings, `TokenBucket::adaptive(false)` turning it off; it takes a
  `SlotRequest` with a cost, returns a `Reservation`, and takes an
  unused one back with `RateLimiter::release`), `SlowDownRule` (which
  errors slow a number down: `ThrottlingErrors`, the `RateLimited`
  codes, `131048` and `131057`) and `Timer` (a `Clock` that can wait
  until a deadline: `SystemClock` on Tokio, `ManualClock` moving at once
  in tests, exact however many senders share it). Failed sends go to a
  `BroadcastPolicy`, given a `SendFailure` (default `Backoff`, on
  `ErrorKind`): the pair rate limit (`131056`) defers only that
  recipient, on Meta's `4^X` schedule; throughput (`130429`) is
  retried; a number in maintenance (`131057`, Meta's throughput upgrade,
  up to a minute) is retried every 20 s (`Backoff::MAINTENANCE_RETRY`);
  the per-user marketing limit (`131049`) is reported, never retried;
  the kinds of `Backoff::STOPS` (token, permission, account,
  classification limit, payment, the spam limit `131048`, registration,
  marketing turned off) stop the run, and so do those of
  `Backoff::CONTENT_STOPS` (the template not found, paused, disabled, or
  its parameters wrong) when every recipient gets the same message; both
  lists are settings (`Backoff::stops`, `Backoff::content_stops`), and
  every delay is at most `Backoff::max_delay` (64 s). Whatever the
  policy, a send is repeated only when `Error::may_resend` holds, the
  client's rule: a timed-out send, or a `131000`, is never replayed;
  `BroadcastBuilder::client` turns the client's own replays off
  (`Client::with_retry`), so every retry is paced. The run keeps its own
  time: a wall clock stepping back neither pauses the pacer nor puts off
  a pending retry. `BotBuilder::pacer` puts a bot's outbound in a
  `PacedOutbound`, so its replies, read receipts and typing indicators
  share the number's budget and slow it down when throttled; a bot
  built with `BotBuilder::client` retries there, each retry after a
  slot, instead of in its client (`PacedOutbound::retry`); `Ctx::pacer`
  gives handlers the pacer. `PacedGroups` and `PacedGroup` wrap the
  client's group operations the same way, and `Pacer::acquire` paces any
  other call. Zero where it means nothing is a `ConfigError` when given.
  One budget per process: a shared `RateLimiter` across replicas is the
  integrator's to plug in (none ships; roadmap B2b), and following a
  throughput upgrade is B2a. No new port and no persistence: a run lives
  in memory (durable, resumable jobs are B3). New dependencies of the
  bot crate, all already in the workspace: `bytes`, `futures`, `time`,
  and `tokio` (`sync`, `time`; `test-util` for its tests).
- `Client::with_retry` (this client, with another `RetryPolicy`) and
  `Client::retry_policy`: the policy moved from the client's shared
  state to each `Client`, so a caller can turn replays off for its own
  calls (the paced broadcast does). `with_token` keeps the policy.
- `Error::may_resend` in `meta-whatsapp-core`: the library's one rule
  for resending a failed send automatically, conservative (a throttling
  code on any status, an HTTP 429, or `131057` on a 4xx only), which
  the client's `RetryPolicy` and the bot's broadcast both follow;
  `GraphApiError::MAINTENANCE_MODE` and `GraphApiError::is_maintenance`,
  the one home of `131057`, which the bot's pacing reads too; and
  `ManualClock::advance_to`, which moves a manual clock forward to a
  time and never back.
- `meta_whatsapp_client::messages::TEXT_BODY_MAX_CHARS` (4096, the text
  limit the client already checked) and `WebhookEvent::KINDS` (every
  value `WebhookEvent::kind` returns), for the bot framework. Both are
  additions: the bot framework changes nothing that the crates already
  on `main` offered, so it brings no breaking change.
- **Planning docs** (no code): [docs/parity.md](docs/parity.md), the
  capability table against Zaileys and Meta's Cloud API (155 rows);
  [docs/categories.md](docs/categories.md), Meta's platform categories
  (40); [docs/roadmap.md](docs/roadmap.md), the plan to parity in
  pull-request-sized items, each with its crate, what it comes after and
  its decisive test, and the owner's touchpoints. A test,
  `crates/meta-whatsapp-rs/tests/docs_tables.rs` (in `just test`), keeps
  their counts, statuses, cross-references and cited symbols in step.
- **meta-whatsapp-server, milestone M1c**: Meta's webhooks into the inbox
  and an event outbox, and polling it. `POST /webhooks/meta` on the public
  listener refuses a missing or malformed `X-Hub-Signature-256` with `401`
  before reading the body, a body over 3 MiB with `413`, one slower than
  15 s with `408`, and a signature no app secret produced
  (`WA_APP_SECRET`, or `WA_APP_SECRET_PREVIOUS` while rotating) with
  `401`; a replica reads at most 64 deliveries and records at most 4 at
  once (`503`, Meta retries), and refused deliveries write at most one
  warning a minute per reason. The library's `WebhookHandler` parses the
  body and leases each event in the shared key/value store (another
  replica delivering it: `503`). Each event goes to the tenant that owns
  its number (under the WABA Meta names) or, naming no number, its WABA,
  and only if Meta dated it no earlier than that binding began: into the
  inbox (`InboxSink`), then into the outbox (`wa_server_events`,
  migration 3), idempotent on the event's key, so Meta's redeliveries
  after a failure (`500`) record nothing twice. Errors and bodies that
  are not webhooks, which the library gives no key, are keyed by the
  signed body and their place in it and deduplicated for an hour only
  (a coordinator's decision, reversible: design D23): the same body later
  is recorded again, as a new event with its own id, so an outage longer
  than an hour records them twice. On Postgres, the insert checks
  the routing again under a lock on the binding: an event whose WABA
  moved, or whose tenant was deleted, created again and bound again
  after Meta dated the event, is operator-only (an undated one, such as
  an error, goes to the tenant holding the binding then). Events of
  numbers or WABAs no tenant holds, events dated more than 7 days and an
  hour ago (replays), `unknown`, `unparsed`, `partner_solution_updated` and any
  type the service has not reviewed (today PR #17's `standby_observed`,
  `thread_control_changed` and `user_action_reported`, which M2 makes
  tenant-visible: design D25, the owner's decision) are operator-only
  rows, never shown to a tenant, logged by size and digest. `GET /v1/events` (scope
  `events`) answers the caller's tenant's events after `after` in the
  tenant's own sequence (`types`, `phone_number_id`, `limit`, pages of at
  most 8 MiB of data), `{data, next_after}`, `410 cursor_expired` past
  retention (`WA_SERVER_OUTBOX_RETENTION`, 7 days by default; design D10,
  decided on 2026-09-26, sets retention per store) or after a tenant of
  the same id was deleted; a read for the rate
  limits (M1b, below). Each tenant has its own sequence (a coordinator's
  decision, reversible until the first release, which the owner
  confirms before then: design D21). An event's id is derived from the
  event under a key derived from `WA_APP_SECRET`, so it keeps it when
  recorded again, until that secret is rotated. Deleting a tenant
  deletes its events (a coordinator's decision beside the retention
  decision D10: design D22, which the owner confirms before the first
  release) and takes it out of every platform
  key's allowed tenants (a coordinator's decision, which the owner
  confirms before the first release: design D24; a tenant created again
  under the id needs a new platform key).
  Event `data` is
  the library's `WebhookEvent` JSON, pinned by snapshots over every
  Meta example among the library's fixtures (PR #17's conformance
  fixtures included; a new fixture directory is walked too). Metrics for deliveries, events by type and audience,
  duplicates and failures. Skill: `meta-whatsapp-rs-server-events`. The
  OpenAPI document now declares the `429` of every rate-limited route
  (M1a's numbers, profile and WABA routes, PR #11, lacked it: additive),
  and a test holds every tenant route to it.
- **Webhook conformance sweep**: every example payload on every page of
  Meta's WhatsApp docs that prints a webhook body (88 pages: the
  `webhooks/reference/*` pages, and the calling, groups, flows,
  business-scoped user id, conversation routing, Direct Send, Embedded
  Signup, solution partner, pricing, marketing messages, templates and
  messages guides that show one) is a fixture of `meta-whatsapp-webhooks`,
  132 of them new, placeholders filled with the pages' own example values.
  The manifest records the two payments pages as not typed yet
  (`OutOfScope`; coverage row 32, planned since 2026-09-26: roadmap P1), two examples printed malformed (`embedded-signup/app-only-install`,
  `direct-send/supported-message-types`) with what is wrong, and two pages
  Meta lists but serves as "Page Not Found" (`webhooks/reference/pricing`,
  `webhooks/message_echoes`).
  `tests/conformance.rs` walks a manifest of every page and fixture and
  checks, for each: the exact events with their WABA, business number and
  user (BSUID and phone number), that every value the example shows
  survives the typed parse, that none falls into an `Other`/`Unknown`
  catch-all, and signed delivery through `WebhookHandler` with dedup. A
  fixture missing from the manifest, or a page example without a fixture,
  fails it. Only an id or a unix time may come back as a string where Meta
  printed a number, a `Failed`/`Completed` second spelling is accepted for
  a `status` only, and the typed form may not invent a value; each check
  has a test that feeds it what it must refuse.
- **Conversation Routing webhooks** (`webhooks/reference/messaging-handovers`,
  `webhooks/reference/standby`, `conversation-routing/*`), formerly
  `Unknown`: `messaging_handovers` → `WebhookEvent::ThreadControlChanged`
  (`fields::MessagingHandoversValue`: `HandoverType`, the `Handover`
  object with `ThreadRole`s, `metadata` and `conversation_context`), and
  `standby` → `WebhookEvent::StandbyObserved` (`fields::StandbyItem`: an
  inbound message, the owner's echo (`StandbyEcho`, whose Send API body,
  template and Flow definitions stay JSON) or a status). A standby copy is
  never a `MessageReceived` (a standby partner must not reply) and its
  dedup key is `standby:` plus the key of the same item outside standby.
  The `messages` field's `conversation_context` (an AI summary of the
  conversation) is `MessagesValue::conversation_context` and
  `MessageReceived::conversation_context`.
- **`fields::ViolationInfo::remediation`**: the calling warnings of
  `calling/call-settings` carry it; it was dropped.
- **`WebhookEvent::UserActionReported`** (`fields::UserAction`,
  `LinkClickData`): the Marketing Messages API's click events, a
  `user_actions` list on the `messages` field
  (`marketing-messages/track-click-events`), made the whole change
  `Unknown`.
- **`PhoneNumberQualityEvent::Flagged`, `AccountUpdateEvent::VerifiedAccount`**
  (shown on `solution-providers/manage-webhooks`, landed in `Other`),
  **`fields::Referral::reference`** (`referral.ref` of
  `ctwa/welcome-message-sequences`, dropped) and
  **`StandbyEcho::recipient`** (the BSUID of an echo sent by BSUID).
- **`fields::Status::template_id`**: Direct Send's status webhook names
  the template the message was sent with
  (`direct-send/supported-message-types`); it was dropped.
- **`meta_whatsapp_client::business_verification`**, partner-led business
  verification for approved Select and Premier Solution Partners
  (`solution-providers/partner-led-business-verification`; the rest of
  coverage row 28 next to credit lines): `BusinessVerification`
  (`Client::business_verification`) with `submit` (`POST
  /{BUSINESS_ID}/self_certify_whatsapp_business`, multipart
  `end_business_id` and one `business_documents[]` part per document;
  never replayed, `{"success": false}` is an error → `SubmissionReceipt`
  with `verification_attempts`, read leniently since the submission is
  spent by then, and `attempts_left`), `submissions` /
  `submissions_stream` (`…/self_certified_whatsapp_business_submissions`,
  filtered by `ListVerificationSubmissions::end_business_id`) and
  `status` (`GET /{BUSINESS_ID}?fields=verification_status`, returning
  `waba::BusinessInfo`, which gains `verification_status` and
  `is_verified`, so `Business::get(&["verification_status"])` reads it
  too). Submitting
  and listing take the partner's system user token, `status` the
  customer's business token (module docs, tests assert each). Checked
  before any request: both ids, one to three documents
  (`VerificationDocument`: PDF, JPEG/JPG or PNG by `DocumentType`, at most
  5 MiB, content matching the declared type, `Debug` without the
  content; limits `MAX_DOCUMENTS`, `MAX_DOCUMENT_BYTES`, and
  `MAX_SUBMISSIONS` per customer). A listed submission is a
  `VerificationSubmission` (`SubmittedInfo`, `reasons()`).
  `SubmissionStatus` and `waba::BusinessVerificationStatus` (re-exported
  here) are `string_enum!`s: case-insensitive, an unknown value kept in
  `Other`; `RejectionReason` (`parse`, `FromStr`, `as_str`, `Display`,
  serde) reads the reasons in both of Meta's spellings
  (`LEGAL NAME NOT MATCHING`, `LEGAL_NAME_NOT_FOUND_IN_DOCUMENTS`), any
  case. New id `meta_whatsapp_core::ids::VerificationSubmissionId`. The outcome still
  arrives as `account_update` `PARTNER_CLIENT_CERTIFICATION_STATUS_UPDATE`
  (`PartnerClientCertificationInfo`, now linked from both sides and
  tested against the partner-led page's example too).
- **meta-whatsapp-server, milestone M1b**: messages, read receipts,
  media, templates, idempotency keys and rate limits.
  `POST /v1/numbers/{pn}/messages` (scope `send`) sends text, media by
  uploaded id or `https://` link, location, contacts, reactions,
  templates (Meta's object) and interactive `button`, `list` and
  `cta_url` messages, each written as Meta's page writes it, to a strict
  E.164 number (a digits-only one is refused before any request), a
  BSUID, both, or a group; anything else, Direct Send included, is `422
  unsupported_message_type`. `POST …/messages/{message_id}/read` marks
  read, with an optional typing indicator. Media (scope `media`): uploads
  checked (type, size, `WA_SERVER_MEDIA_MAX_BYTES`) before any request;
  downloads verified against Meta's SHA-256 before the first byte (`502
  integrity`), at most `?max_bytes=` (16 MiB), or streamed with
  `?stream=true`, where a mismatch aborts the connection; `X-WA-SHA256`;
  deletes; at most `WA_SERVER_MEDIA_CONCURRENCY` transfers in memory and
  `WA_SERVER_MEDIA_STREAMS` streamed downloads per replica, one tenant
  holding half of either at most. A media id is digits and must be the
  number's (Meta's `phone_number_id` on the lookup and the deletion; a
  deletion looks the id up first); a streamed download is forwarded one
  chunk behind, so a mismatch never delivers the whole file; downloads
  carry a sandboxing `Content-Security-Policy`. Templates (scope
  `templates`): list (cached 60 s per tenant's WABA, least recently used
  pages evicted first), get (found through the WABA's own list: Meta's
  template object does not name its WABA), create from Meta's JSON
  (checked locally; a key the library would drop is `422` on its path,
  while Meta's flat positional `body_text`, which the library writes as
  `[[..]]`, is sent; the shapes it cannot carry, payment buttons,
  `optimization_spec` and the pre-v21 one-tap button fields, are
  refused, and so was a URL button's `app_deep_link` until roadmap L24
  (see Changed); `template_rejected`, `template_limit_reached`),
  delete by name or name and id (an `audit` event, `templates_deleted`
  or `template_deleted`). Another tenant's media or template id is
  `404 not_found`, like a missing one; on those routes a `190` stays
  `409 reconnect_required` and a Meta 5xx a `502`.
  `Idempotency-Key` on sends, uploads and template creation, scoped to
  the tenant, stored in Postgres (`wa_server_idempotency`, service
  migration 2) or memory: a repeat gets the kept answer with
  `Idempotent-Replayed: true` and never a second request; an answer
  proving nothing was sent releases the key; another request under it is
  `422 idempotency_key_reused`, a running one `409
  idempotency_in_progress`, one whose lease (twice the Graph timeout)
  lapsed `409 outcome_unknown`; kept `WA_SERVER_IDEMPOTENCY_TTL` (24 h),
  purged by one replica at a time. Rate limits per tenant, route class
  and replica (sends 20/s burst 40, reads 50/s, template management 2/s,
  `WA_SERVER_RATE_*`), `429 too_many_requests` with `Retry-After`, before
  ownership and the vault. Metrics for idempotent repeats and refused
  requests. New dependencies of the service: `multer` (the multipart
  parser axum's own extractor wraps) and `base64` (Meta's digests).
  Guide: docs/guides/server.md; skill: `meta-whatsapp-rs-server-send`.
- **meta-whatsapp-server, milestone M1a**: the HTTP service of
  docs/design/server.md, for apps not written in Rust
  (`crates/meta-whatsapp-server`, binary `meta-whatsapp-server`, not
  published, a workspace member but not a default one). One deployment
  per Meta app, many tenants; tenant keys, platform keys acting for a
  tenant named in `WA-Tenant`, and admin keys, all `wak_<id>_<secret>`,
  kept as SHA-256 digests, compared in constant time, optionally
  expiring; a configuration that refuses to start on a blank secret, a
  missing vault key or pepper with Postgres, memory storage in
  production, identical binds, partial Solution Partner settings, a
  plain-http Graph endpoint outside development or a vault key id used
  twice; a public listener (`GET /webhooks/meta`, Meta's subscription
  check, and `/livez`) and an internal one (the `/v1` API, `/readyz`,
  `/metrics`, `/v1/openapi.json`, `/v1/version`), both with a header read
  timeout, a connection cap and a request deadline; its own Postgres
  tables (`wa_server_*`) migrated after the library's under an advisory
  lock, expand-only; the admin API (tenants, keys, platform keys,
  attaching the platform's own WABA after listing its numbers from Meta
  and subscribing the app to it (a refused subscription leaves it
  attached and says so, `step: subscribe_app`, `resumable: true`),
  reading a binding, the D4 unbind, which deletes the token, usable or
  not, before the bindings, vault key rotation within the request
  deadline) and CLI (the first admin key, listing and revoking keys,
  `vault rotate` on Postgres, without a deadline; on memory storage in
  development, `serve` prints a one-time admin key instead); the numbers
  and business profile routes and disconnection, each behind the
  authorization order (key, tenant, scope, ownership, then the vault);
  errors whose codes are `ErrorKind::as_str()`, plus `405
  method_not_allowed` and `409 tenant_exists`, with Meta's `details` only
  where the design allows it, bounded and stripped of control and format
  characters and line separators; JSON request logs with the key's
  public id and audit events for operators' changes, without secrets,
  tokens or phone numbers; a committed OpenAPI 3.1 document
  (`crates/meta-whatsapp-server/openapi/v1.json`) that a test compares
  with the generated one. `just test-live` runs its Postgres tests too,
  and `just ci` now needs Node 24 for `just skills-ts`. Guide:
  docs/guides/server.md; skill: `meta-whatsapp-rs-server`. Sends, webhooks
  in, the inbox, Embedded Signup, OTP, the image and the TypeScript client
  are the next milestones.
- **`ErrorKind::as_str()` and `ErrorKind::ALL`**: every error kind has a
  stable `snake_case` name (`TemplateParameterMismatch` →
  `"template_parameter_mismatch"`), for an HTTP API's error code, a log
  field or a metrics label, and `ErrorKind::ALL` lists every kind once
  (`Unknown` last; do not rely on positions), so code that must decide something per kind can
  iterate it in a test (`ErrorKind` is `#[non_exhaustive]`: a new kind then
  fails that test instead of falling into a catch-all arm). A name never
  changes once given, even if its variant is renamed; a unit test pins
  each one, and the build fails if a kind declared before `Unknown` (which
  stays the last variant) is missing from the list.
- **Solution Partner onboarding** (per deployment): configure
  `EmbeddedSignup::solution_partner(SolutionPartner::new(system_token,
  system_user_id, credit_line_id))` and every onboarding shares your
  credit line between `subscribe_app` and `register_phone`, Meta's
  order. `CreditSharing::ShareAndAttach` (default, Meta's current method)
  first adds your system user to the WABA (`assign_system_user`), then
  calls `whatsapp_credit_sharing_and_attach` with the system user token;
  `CreditSharing::ShareThenAttach` shares with the verified owner business
  and attaches with the merchant's token. **The approval is required**:
  plain `onboard` is refused before the code is exchanged
  (`CreditError::ApprovalRequired`); `onboard_with_approval` records the
  approval in the ledger for the token record it stores, `resume` shares
  only for a WABA whose stored token record was approved so, and
  `EmbeddedSignup::resume_with_approval` approves a token stored without
  one (Tech Provider mode before a switch, or stored again since). The
  currency
  (`OnboardingRequest::currency`, else `SolutionPartner::default_currency`)
  is required before the code is exchanged, and the first one is sealed:
  another is refused later. `share_credit_line` checks before it posts,
  in `onboard_with_approval` and `resume` alike (the owner's records and
  the recorded allocation, each with its `request_status`, against the
  WABA's `primary_funding_id`), under a per-WABA lease renewed right
  before each post, so two concurrent onboardings cannot both post
  (`CreditError::Busy`, retryable). A share whose answer is lost (a
  timeout, a 5xx) is `CreditError::Reconcile`, not retryable: `resume`
  then checks before it posts again, and posts again only when Meta shows
  nothing funding the WABA (which assumes Meta lists a share as soon as it
  applied it; undocumented). A `pending_share` flag is sealed before each
  post and cleared once its allocation is recorded or Meta provably did
  nothing; a pending share nothing explains, on a WABA something funds, is
  `CreditError::Reconcile`. A two-call share whose attach Meta refused is
  `CreditError::AttachFailed` (the share went out; `resume` attaches it).
  Without the owner business nothing is shared
  (`CreditError::OwnerUnknown`). **A revoked business is not funded
  again** (marked by `revoke_credit_line`, or only `DELETED` records on
  Meta's side: `CreditError::Revoked`, `EmbeddedSignup::is_credit_line_revoked`;
  a `request_status` Meta does not document: `CreditError::StatusUnknown`)
  unless the request says `OnboardingRequest::reshare_after_revocation()`,
  which is business-wide in effect: a successful re-share clears the
  business's marker, so its other WABAs are no longer refused either.
  A revocation that runs while a share is posted ends with the line
  revoked or the share reported: the share re-reads the marker after its
  post, including one whose answer was lost, and revokes by business what
  it may have made (`CreditError::Revoked` with `posted` once that is
  revoked, else `CreditError::Reconcile` with the share kept pending); the
  revocation, meanwhile, reports a WABA whose share is pending and of
  which it revoked nothing as `RevocationIncomplete` (`share_pending`,
  retryable), never as done; and a later onboarding of that business
  answers `Reconcile`, not `Revoked`, while the share is pending. The
  opt-in clears the marker only by compare-and-swap. The allocation is
  returned (`Onboarded::allocation_config_id`) and kept in a sealed credit
  ledger (`TokenVault::credit` → `StoredCredit`,
  `TokenVault::revoked_business` → `RevokedBusiness`) that
  `TokenVault::delete` leaves, re-sealed on read and by `TokenVault::rotate`
  (offboarded WABAs included) and `TokenVault::rotate_business`, so the
  token record keeps its previous format. `EmbeddedSignup::revoke_credit_line(&waba,
  owner_business_id, &vault)` marks the business first, then revokes from
  the recorded owner (else the business Meta's record of the recorded
  allocation names, written back into the ledger; else a signed webhook's
  `owner_business_id`, only if the line has records naming it; a
  contradicting one revokes nothing; one whose check failed is marked
  once the revocation's own lookup finds records naming it). An
  unreadable token record, credit record or revocation marker (replaced),
  a failed lookup or a failed marker write does not stop what the other
  sources can revoke; what is left undone is
  `CreditError::RevocationIncomplete`, with the report (a ledger write
  that failed is its `ledger`, which a repeat writes again).
  `EmbeddedSignup::revoke_business_credit_line` revokes from a business id
  alone. `EmbeddedSignup::offboard` revokes first and deletes the token
  second (`Offboarded`), so `PARTNER_APP_UNINSTALLED` and
  `PARTNER_REMOVED` end revoked in either order; with nothing to revoke
  and no share in the ledger it just deletes, a recorded share it cannot
  find keeps the token (`CreditError::Reconcile`), and so does a pending
  share it revoked nothing for (`RevocationIncomplete`, retryable). The
  Tech
  Provider flow is unchanged, request for request. `SolutionPartner`'s
  system token is private and never in `Debug`.
- **`EmbeddedSignup::clear_pending_share(&waba_id, cleared_by,
  acknowledged_funding, &vault)`** (Solution Partner mode): an operator's
  way out of a share whose answer was lost and that Meta never lists,
  which kept every revocation of the WABA at
  `RevocationIncomplete { share_pending }` and `offboard` from deleting
  the token. Called after checking Meta Business Suite, it posts nothing
  and holds the WABA's credit lease (a share running meanwhile makes it
  `CreditError::Busy`, and so does a credit record written during its
  check, a key rotation included). It checks Meta first: the line's
  records for the owner business and the recorded allocation, each with
  its `request_status`, and the WABA's `primary_funding_id` (with the
  stored merchant token). An active record, one of undocumented status,
  or one the lookup returns naming no business clears nothing
  (`PendingShareClearance::NotCleared(SharesFound)`; a record funding the
  WABA is recorded as its allocation, as `resume` records a share it
  finds). So does a `primary_funding_id` that no record explains
  (`SharesFound::unexplained_funding`), unless `acknowledged_funding` is
  exactly that id: it may be the lost share itself, applied before Meta's
  lookup lists it, and only a person looking at Meta Business Suite can
  tell it from the merchant's own card. Otherwise the pending share is
  cleared and a `ClearedShare` (who, when, the pending share's time, the
  acknowledged funding) is appended to `StoredCredit::cleared_shares`,
  sealed with the record; revocation and offboarding then behave as if
  nothing had been posted. Refused before anything is sent when nothing
  is pending. A share whose post outlived its 300 s lease and whose
  answer is lost (or not recorded) sets the pending flag again, even when
  a clearance took the expired lease and cleared it meanwhile; keep the
  request timeout (`ClientBuilder::timeout`) well below the lease. An
  operator-only call: `cleared_by` should be the operator id of your
  authenticated staff session, never taken from a merchant's request; it
  is refused when blank, longer than `MAX_CLEARED_BY_CHARS` (256)
  characters, or containing control, format or line separator
  characters, and `ClearedShare`'s `Debug` redacts it. It needs a
  merchant token that still works, which after `PARTNER_REMOVED` it may
  not; a merchant who connects again stores a new one.
  **Upgrading:** a revision older than this one drops the trail whenever
  it writes a WABA's credit record, so rolling back (or running an older
  revision beside this one) loses audit entries; keep your own
  append-only log of each returned `ClearedShare` as well. From this
  revision on, fields a later revision adds to a credit record or to an
  audit entry are kept when this one writes it.
- **`EmbeddedSignup::onboard_with_approval`** (and
  `resume_with_approval`): your check of the verified WABA, owner business
  and numbers (`VerifiedOnboarding`) runs after `verify_assets` and before
  `store_token`; a refusal is step `approve` and nothing is stored,
  subscribed or shared. Required for a Solution Partner (after `onboard`
  the line would be attached); what it checks stays your policy
  (`OPEN_QUESTIONS.md` #6).
- **`Error::Credit(CreditError)`**, a node of the error tree for the
  Solution Partner credit steps: each variant decides `is_retryable` and
  `may_have_been_sent` (`Busy` is retryable; a raced share, a share to
  reconcile, a share whose attach failed and a revocation's `DELETE`s may
  have been sent), and `RevocationIncomplete` carries the
  `CreditRevocation` report with the failed, unconfirmed and unattributed
  records, an unsettled pending share and a ledger failure instead of
  leaving them in a log line. `kind()` is `Unknown` for the states only a
  person can settle (`Reconcile`, records naming no business),
  `ServiceUnavailable` for what a later call can finish.
  `Error::credit()` looks through `Error::Step`. `CreditRevocation` is
  defined in `wa_core::error` and re-exported from
  `wa_client::credit_lines`.
- **`wa_client::credit_lines`**: `CreditLines` (`Client::credit_lines`)
  with `list`/`list_stream` (`extendedcredits`), `share_and_attach`,
  `share`, `attach`, `receiving_credential`, `primary_funding`,
  `allocations_for` (accepts the page's single object and a
  `{"data": [...]}` page, follows cursors, never quotes the business name
  in an error), `revoke`, `revoke_for_business` (→ `CreditRevocation`:
  only active records naming that business, each confirmed `DELETED`,
  every one attempted, records naming no business reported rather than
  revoked; anything left undone is `CreditError::RevocationIncomplete`),
  `allocation_status` (`AllocationConfig::is_active` only without a
  `request_status`, `is_deleted` for `DELETED`), and `is_shared`;
  `WabaCurrency` (the six supported codes, `Other` only on purpose). New
  ids in `wa_core::ids`: `CreditLineId`, `AllocationConfigId`, `FundingId`
  (both sides of the `is_shared` comparison: a receiving credential and a
  WABA's `primary_funding_id`, so neither can be compared with an
  allocation or WABA id by mistake) and `SystemUserId`
  (`SolutionPartner::system_user_id`; `Waba::assign_user` still takes a
  `&str`, as it assigns any business user).
- **Coexistence in the CMS inbox**: `InboxSink` records the merchant's
  WhatsApp Business app messages (`MessageEchoed`: outbound, `Sent`, in the
  customer's conversation; an echoed revoke deletes the original) and the
  synchronized chat history (`HistorySynced`: each message in its documented
  direction and status, idempotent by message id, chunks in any order, a
  declined sync records nothing). One malformed history item is skipped
  and logged by position instead of failing the delivery, including when
  it made the whole `history` value arrive as `WebhookEvent::Unknown`.
  Synced history opens no local reply window and is never unread, and the
  media content Meta sends after a `media_placeholder` fills it (see
  "Changed", `ConversationStore`).
- **Adoption helpers**: `Error::may_have_been_sent()` (whether a failed send
  could still have been delivered — the line between "fix and resend" and
  "reconcile first"), `Inbox::window_is_open` (the reply window by the
  inbox's own clock, the same check `reply` makes), a `testing` feature on
  `wa-rs` (no second pinned `wa-core` dev-dependency), and a `redis`
  re-export next to the `sqlx` one.
- **Skills gate, three holes closed**: a Rust block may no longer quote the
  inside of a string (raw or not) or a comment of an example, nor an item
  under a `cfg` that `--all-features` never enables (the
  `#[cfg(not(feature = …))]` arms of `crates/wa-rs/examples/*.rs`); and
  every `references/*.md` must carry a well-formed stamp under its title,
  like its `SKILL.md` (`just skills-check` alone passed a malformed date
  and missed a misspelled stamp). After the security review of b805dac:
  raw C strings (`cr"…"`, `cr#"…"#`) are strings to both lexers; a
  `cfg(` inside a `cfg_attr` removes its item; `cfg(test)` never holds in
  `crates/wa-rs/examples/*.rs` (built as examples), whose files are now
  checked for block comments, `macro_rules!` and any `cfg` but the
  `postgres` arms like the skills' own examples.
- **Granular consumer skills**: 24 task-shaped skills with compiled example
  files, and a gate (`crates/wa-rs/tests/skills.rs`, `just skills-check`)
  that keeps snippets, API names, links, frontmatter and stamps true. The
  developer skills in `.claude/skills/` are marked internal so
  `npx skills add vaam-apps/wa-rs` offers only the consumer skills.

- **Workspace**: `wa-core` (error tree, ids, ports), `wa-client`,
  `wa-webhooks`, `wa-adapters`, `wa-typst`, and the `wa-rs` facade with a
  prelude and a `client(token)` shortcut. Graph API v25.0 by default.
- **Error tree**: `thiserror` nodes with `anyhow` opaque leaves;
  `ErrorKind` classifies every documented Graph error code; retry policy
  never replays a non-idempotent send on a timeout.
- **Embedded Signup**: launch options, session events, code exchange,
  `debug_token`, verification of browser-supplied ids (grants, phone
  ownership, owner business), encrypted token vault with key rotation and a
  phone → WABA index, tenant-bound signup sessions, `onboard`/`resume`,
  coexistence sync.
- **Webhooks**: verify-token and `X-Hub-Signature-256` checks (multi-secret,
  fail-closed), typed payloads for every documented field, BSUID
  identities, normalized events, leased dedup, PII-free logs, axum router
  and SSE.
- **Messages and media**: every message type incl. interactive, commerce,
  flows, calling and group sends; read receipts and typing indicators;
  verified streaming media downloads; Resumable Upload.
- **Templates and authentication**: management, library, migration, typed
  definition and send-time components; authentication templates; an OTP
  service bound to E.164 numbers with hashed storage, CAS-counted attempts,
  cooldown and a per-number issue limit.
- **Also**: In-App Signup, WABA and phone number management, business
  profile, commerce settings, Flows (management + data-endpoint crypto via
  aws-lc-rs), Marketing Messages API, analytics, QR codes, block users,
  Groups, Calling signalling, Direct Send.
- **CMS inbox** (`wa_rs::inbox`): webhook events into a conversation store,
  24-hour-window-checked replies with the merchant's token.
- **Adapters**: reqwest transport; memory, Postgres and Redis stores with
  executable conformance suites; channel, broadcast, fan-out, filter, fn and
  tracing sinks.
- **Typst**: deterministic, sandboxed invoice/receipt/voucher rendering to
  PDF/PNG.
- **Examples**: send a message, CMS inbox server, Embedded Signup server
  (both bearer-authenticated per tenant, on `127.0.0.1` by default), OTP
  login, invoice document.
- **Tooling**: `just ci` gate, CI running it, `cargo xtask meta-docs`,
  Claude Code dev container with a fail-closed default-deny firewall,
  project skills and agents, consumer skills (`npx skills add vaam-apps/wa-rs`).

### Deprecated

- `EsVersion::V2`, `V3`, `V2PublicPreview` and `V3PublicPreview`: Meta
  deprecates Embedded Signup v2 and v3, including their public previews,
  on 2026-10-15 (`embedded-signup/onboarding-customers-as-a-solution-partner`).
  Use v4, which needs no `version`.

### Changed

- **Three more Graph codes are classified now, whichever call they answer**
  (roadmap L28, design D241): `131030` (a recipient outside a public test
  number's allowed list) is `ErrorKind::Undeliverable`, `131044` (no valid
  payment method) is `ErrorKind::Payment`, and `613` (a rate limit) is
  `ErrorKind::RateLimited`; all three were `ErrorKind::Unknown`. A send
  route answers `422 undeliverable`, `403 payment` or `429 rate_limited`
  where it answered `502 unknown`, and `613` is now retryable, and
  resendable for a non-idempotent request, as every `rate_limited` is.
  Code that branched on `Unknown` for them has to branch on the new
  kind. The calling page documents them for calls; the messages page
  (`support/error-codes`, read 2026-11-06) lists none of the three, so the
  calling page's meaning is the only one on record.
- **Three Graph codes are classified now, whichever call they answer**
  (roadmap L27, design D170): `131020` ("Cannot send messages to single
  member groups", a group message) is `ErrorKind::Undeliverable`, `131041`
  ("the group was not found") is `ErrorKind::NotFound`, and `131059` (an
  expired or corrupted pagination cursor) is the new
  `ErrorKind::InvalidCursor`; all three were `ErrorKind::Unknown`. Code
  that branched on `Unknown` for them has to branch on the new kind;
  none is retryable or resendable (as `Unknown` was not). In the service, a
  send route answers `422 undeliverable` for `131020` and `404 not_found`
  for `131041` where it answered `502 unknown` (Meta's code is still in
  the answer), and a listing answers `422 invalid_cursor`. Meta's
  general error-codes page documents none of the three with another
  meaning (read on 2026-11-05). The other codes of the Groups API
  (`131201`-`131215`) were `Unknown` too and are classified by the entry in
  Added.
- **Breaking for a backend built outside this repository** (roadmap
  M2c): `meta_whatsapp_server_core::backend::Backend` gains a required
  `webhooks()` (the new port `webhooks_out::store::WebhookStore`; the
  `conformance` suite `webhooks_out` checks it), and
  `meta_whatsapp_server_core::operation::Operation::ALL` is a `[Self; 54]`
  (was 45 with M2f's `EraseCustomer`: nine webhook endpoint operations). The HTTP crate's
  `state::Settings` gains `webhooks_out`, `None` by default.
- **The service's core** (roadmap M2f): `outbox::Outbox` gains a
  required `erase_contacts` (a backend of your own must answer it: delete
  the tenant's own rows of the number, never an operator-only one, whose
  `NewEvent::contacts`, kept at insert, name one of the identities; the
  `conformance` suites check it), and `model::Scope` and
  `operation::Operation` gain a variant each (`Erasure`,
  `EraseCustomer`): a `match` over either outside this repository must
  follow.
- **The service's core** (roadmap M5a): `messages::MessageType` gains
  `Pin`, `messages::InteractiveType` ten variants;
  `messages::SendMessage` and `ReplyMessage` gain `pin`, `category`,
  `ttl_seconds` and `direct_send_config`; `messages::InteractiveObject::body`
  is an `Option`; `messages::InteractiveAction` gains `cards`,
  `catalog_id` and `product_retailer_id`, and its `sections` are
  `messages::SectionObject`s (a list's or a product list's);
  `messages::ActionParameters::Order` carries any type's parameters
  object, and its `Debug` shows the object's keys only. Code that
  matches on these enums exhaustively, or builds these structs with a
  literal, must follow. `messages::refuse_unsupported` no longer
  refuses Direct Send's keys.

- **Breaking for code naming the arrays' lengths** (roadmap M2d):
  `meta_whatsapp_server_core::events::TENANT_EVENT_TYPES` is a
  `[&str; 34]` (was 28) and `OPERATOR_EVENT_TYPES` a `[&str; 3]` (was
  6). Over HTTP the change is additive (`KnownEventType` grows; a client
  defaulting on an unknown type sees nothing break); a client that
  ignored the three types because no tenant received them now gets them.
- **The service's core** (roadmap M2e): `outbox::Outbox` gains a
  required `received_media` (a backend of your own must answer it: the
  rows that recorded a media id, kept at insert from
  `NewEvent::received_media`; the `conformance` suites check it), and
  `media::Media::new` takes the bundle's outbox as a fourth argument. An
  API adapter or a backend built outside this repository must follow.
- **Breaking — an order's expiration description is optional** (roadmap
  P1d): `OrderExpiration::description` is an `Option<String>`
  (`OrderExpiration::new` still sets it; `OrderExpiration::at` leaves it
  out), because the checkout button template page sends a button's
  expiration without one. An `order_details` message still requires it
  (`payments-in/pg`). Code reading the field gets an `Option`.
- **New public fields** (roadmap P1d): `payments::OrderDetailsParameters`
  gains `shipping_info` and `coupon`, and `payments::PaymentSetting` the
  `ThirdPartyValidation` variant (the enum is `#[non_exhaustive]`). Code
  building the struct with a literal must add them (`None`); its
  constructors set them.
- **The service's core** (roadmap P2): `messages::InteractiveAction::parameters`
  is a `messages::ActionParameters` (a URL button's, or a payment
  message's Meta object), not a `CtaUrlParameters`;
  `messages::InteractiveType` gains `OrderDetails` and `OrderStatus`,
  `model::Scope` `Payments`, `operation::Operation` the seven payment
  operations. Code that matches on them exhaustively, or builds an
  `InteractiveAction` with a URL button's parameters, must follow.
- **Breaking — one shape for every open enum** (roadmap L20a, decided as
  OPEN_QUESTIONS #27, now closed). Every enum Meta may extend, 197 of them in
  `meta-whatsapp-client`, `meta-whatsapp-webhooks` and core, is now
  generated by one macro, `meta_whatsapp_core::open_enum!` (new): the
  documented values as variants and any other value kept verbatim in
  `Other(String)`, which serializes back unchanged. What changes for
  your code:
  - **`Unknown(String)` is `Other(String)`** in the Flows and Marketing
    Messages enums (`FlowCategory`, `FlowStatus`, `FlowAssetType`,
    `PublicKeySignatureStatus`, `EndpointAction`, Flow JSON's
    `FontWeight`, `InputType`, `LabelVariant`, `MediaSize`,
    `CalendarMode`, `Weekday`, `ScaleType`, `PhotoSource`, `LayoutType`,
    `DataType`; `BidStrategy`, `DateInterval`, `OnboardingStatus`,
    `TermsStatus`, `ProductPolicy`, `AgreementStatus`) and in
    `business_profile::Vertical`.
  - **A documented `OTHER` is renamed**, since `Other` is the catch-all:
    `FlowCategory::Other` is `FlowCategory::OtherCategory` and
    `Vertical::Other` is `Vertical::OtherVertical` (both still `"OTHER"`
    on the wire).
  - **The unit `Unknown` catch-all is gone**: `CodeVerificationStatus`,
    `NameStatus`, `PhoneNumberStatus`, `PlatformType`,
    `MessagingLimitTier`, `AccountMode` (phone numbers), `StorageStatus`,
    `SignupStatus`, `embedded_signup::TokenType`, the send response's
    `MessageStatus`, `AccountReviewStatus`, `OwnershipType` and
    `AssignedUserType` keep an unlisted value in `Other(String)`, and
    write it back as Meta sent it (they wrote `"UNKNOWN"`, or
    `"Unknown"`, instead). Match `Other(_)` where you matched `Unknown`.
    These 12 of them that were `Copy` no longer are: clone, or borrow.
  - **`#[non_exhaustive]`** is now on the analytics enums, the calling
    enums (`CallPermissionStatus`, `CallPermissionActionName`,
    `FeatureStatus`, `CallIconVisibility`, `DayOfWeek`, `AudioCodec`,
    `VoicemailTrigger`, `RestrictionType`), `JoinApprovalMode` and
    `Vertical`, as on every other open enum: a `match` needs a wildcard
    arm.
  - **Parsing a non-string value** where an open enum is expected keeps
    its JSON text in `Other` (`42` reads as `Other("42")`), as the
    webhook enums already did; the client's enums refused it. Flow JSON's
    enums still refuse it (`#![string_only]`), so a component with a
    wrongly typed property is still kept raw.
  - **Added on every open enum**, where it was missing: `as_str`,
    `Display`, `From<&str>`, `From<String>`, `FromStr` (infallible),
    `Serialize`, `Deserialize`, `Hash` (for example `Deserialize` on
    `DirectSendCategory` and the Embedded Signup launch options' enums,
    `Serialize` on `CurrentStep` and the send response's
    `MessageStatus`). `RejectionReason::parse`,
    `DataLocalizationRegion::from_code` and `WindowEventKind::from_name`
    stay, the same as `From<&str>`. Stored names (`WindowEventKind`) and
    every wire spelling are unchanged.
  - Left as they are, not being string enums: the structured catch-alls
    (`Unknown { raw }`, `WebhookEvent::Unparsed`, the templates'
    `Other(Value)`), `MessageProductType::Other(u16)`, and two request
    values, `WabaCurrency` (its parse still refuses an unlisted code)
    and `GatewayProvider` (its variants carry each gateway's fields).
- **New public fields** (roadmap P1c): `templates::ParameterAction`
  gains `order_details` and `payment_request`, and
  `webhooks::fields::Status` gains `status_type` and `payment`. Code
  that builds either with a struct literal and no `..` base must add
  them (`ParameterAction` is `Default`); parsing and serialization are
  unchanged for what parsed before, but for a payment status: its
  `payment` and `type` were dropped and are now kept, and its `status`,
  `MessageStatus::Other("captured")` before, is `MessageStatus::Captured`
  (`Pending` likewise).
- **Breaking — the durable jobs' operations are `JobStore`'s** (roadmap
  B3b): `KvJobs::schedule`, `cancel`, `rerun`, `get` and `observe` are
  no longer inherent methods but the `JobStore` trait's (bring it into
  scope: `use meta_whatsapp_bot::JobStore`); `JobRunner::builder` takes
  any `impl JobStore` (a `KvJobs` as before; `builder_shared` for an
  `Arc<dyn JobStore>`); `JobFeedback` wraps any store. `KvJobs`
  records a send's outcome after reading its marker again (one more
  `KvStore` read per send), so its runner-side steps stand alone; its
  stored records are unchanged.
- **Breaking: pre-verified ids are typed** (roadmap L11c).
  `embedded_signup::PreVerifiedPhone::ids` is a
  `Vec<PreVerifiedPhoneNumberId>` (it was `Vec<PhoneNumberId>`), and
  `LaunchOptions::pre_verified_phone_ids` takes them;
  `waba::NewPhoneNumber::preverified_id` is a
  `PreVerifiedPhoneNumberId` (it was a `String`). Build them with
  `PreVerifiedPhoneNumberId::new` (digits only). A pre-verified number is
  not a business phone number: once claimed, Meta gives it another id.
  `LaunchOptions::validate` and `Waba::create_phone_number` refuse an id
  that is not digits (one built with `new_unchecked`).
- **`TablePrefix` is `meta_whatsapp_adapters::store::TablePrefix`**
  (roadmap L8), shared by the Postgres and SQLite adapters;
  `store::postgres::TablePrefix` still names it. Its error message says
  "table prefix" rather than "Postgres table prefix". The adapters'
  `sqlx` dependency now enables its Postgres driver, TLS and macros
  through the `postgres` feature only (they were on the dependency), so
  `sqlite` alone links none of them; nothing changes for a build with
  `postgres`.
- **Breaking for a custom `ConversationStore`** (roadmap B4): the port
  gains a required method, `trim_conversations` (see Added, "A cap on
  each conversation's history"); implement it and run
  `conversation_conformance::run` again. The in-tree memory and Postgres
  stores implement it; nothing else changes for their users.

- **Breaking for a custom `RecordStore`** (roadmap M3a): seven required
  methods, `save_signup_attempt`, `signup_attempt`, `signup_attempts`,
  `delete_signup_attempt` (Embedded Signup's kept attempts, one per WABA,
  gone with its binding), `set_credit_allocation_if` (a Solution
  Partner's allocation on the binding it was made for) and
  `record_vault_entry`, `vault_entries` (the vault's records kept past a
  binding, for a key rotation); run `conformance::run` again (its `signup`
  suite checks them). The core's `VaultRotation` gains `records` and
  `failed_records`; the HTTP crate's `Settings` gains `signup` (`None`:
  every signup route is `409 signup_not_configured`; `serve` sets it when
  `WA_APP_ID` and `WA_ES_CONFIG_ID` are); `Config` gains
  `account_update_confirmation`; `inbound::Pipeline` gains
  `with_account_actions`. `Operation::ALL` has four more operations.
- **Breaking for a custom `RecordStore`** (roadmap M3c): two required
  methods, `otp_settings` and `set_otp_settings` (a tenant's OTP
  settings, in `OtpSettings::to_stored`'s layout, gone with the tenant);
  run `conformance::run` again (its `otp` suite checks them). For a
  custom `Observer`, the new `otp` method has a default that observes
  nothing. `RateLimits` gains `otp_issue` and `otp_verify`, and the
  HTTP crate's `Settings` gains `otp` (`None`: every OTP request is `409
  otp_not_configured`; `serve` always sets it, with a throwaway pepper on
  memory storage). The server's `Config::otp_pepper` is now the core's
  `OtpKeys`, and `Config` gains `otp_default_tenant`.
- **Breaking for a custom `Backend`** (roadmap M2b, the coordinator's
  decision of 2026-11-01): the bundle gains a required method,
  `Backend::notifier()`, with no default; a backend built outside this
  repository adds one (a `notify::LocalNotifier`, built once and handed
  out on every call, for a backend whose replicas are one process; its
  database's notifications for several) and runs `conformance::run`
  again (its `live` suite checks it). `listen::Limits` gains
  `write_timeout`: a literal of it adds the field (`WRITE_TIMEOUT`). The
  in-tree memory and Postgres backends do.

- **Breaking for a custom `RecordStore`** (roadmap M2h): `NumberBinding`
  gains two fields (`attached_at`, `previous_tenant_released_at`), and
  `bind_waba` and the unbinds must record a number's release and read it
  when a binding takes the number anew, as the port's documentation now
  says; run `conformance::run` again (its records, races and inbox suites
  check it). The in-tree memory and Postgres backends do; on Postgres,
  migration 5 runs at start like the others.

- **`meta-whatsapp-server serve` refuses a backend whose inbox applies
  another retention than `WA_SERVER_INBOX_RETENTION`** (roadmap M2a): a
  backend an integrator serves with `serve_with` or `serve_until`, or
  opens through a `BackendFactory` of their own that does not implement
  `open_with`, must be built with the configured retention (the default,
  `keep`, is what every backend applies unless built otherwise, so a
  deployment that sets nothing is unaffected). Housekeeping rounds now
  also purge the inbox by the store's retention.

- **The service routes a moved WABA's events by the rules of D36**
  (roadmap S2b). Behaviour: after a WABA moved to a tenant from another
  one, its undated tenant-visible events (errors, history chunks,
  undated group updates) are operator-only for 7 days and an hour after
  the move by default (they reached the new holder before:
  `WA_SERVER_UNDATED_AFTER_MOVE=current_holder` keeps that), its inbox
  included; a WABA no other tenant held is unaffected, and keeps the
  events of its binding's first second, which were operator-only since
  S2 (that rule now applies after a move only, with the skew margin);
  a `190` answered to a capability made before its binding was
  refreshed for its own tenant no longer marks the numbers
  `reconnect_required`; a capability made while a refresh lands, and an
  attach whose confirmation finds another attach of its tenant landed
  after its binding, are `503 storage_unavailable` (retryable), as for
  a move (that attach keeps the token it stored, its tenant's own); a
  new binding on Postgres begins no earlier than the unbinding it
  follows. The WABAs bound before migration 4 keep S2's rules (their
  history unknown); an unbind made by an earlier release, before the
  upgrade or during its rolling deploy, is not recorded, so do not move
  WABAs between tenants in the 7 days and an hour before the deploy nor
  during it. `openapi/v1.json` and the
  event data are unchanged.
  **Breaking** in the service's crates (`publish = false`):
  `outbox::RouteGuard` has a new field `after_move` (`outbox::AfterMove`;
  `AfterMove::default()` is the rule before for an undated event), and
  `outbox::began_by` is gone (`RouteGuard::admits`, `dated_bounds`);
  `events::route` and `events::owner` take a `&events::Routing` (the
  arrival, the replay bound and the `MoveRules`) instead of the replay
  bound; `model::WabaBinding` and `model::BindingEpoch` have new fields
  (`generation`, `previous_tenant_unbound_at`), and a backend of your
  own must keep the tombstone and the generation as the port's docs say
  (`RecordStore::bind_waba`, `unbind_waba`, `unbind_waba_if`,
  `delete_tenant`), which the conformance suite checks.
- **`FanoutSink` returns the first transient error before any permanent
  one** (`meta-whatsapp-adapters`, roadmap L21a): it returned the first
  error in the order the sinks were added. A fan-out is permanent only
  when every failing sink was, so a dead-letter store never acknowledges
  an event another sink could still take. Test:
  `a_transient_error_wins_over_a_permanent_one`.
- **`DeliveryReport` has a `dead_lettered` count** (`#[non_exhaustive]`
  already, so additive).
- **Graph error `131070` is `ThreadOwnedElsewhere`**
  (`meta_whatsapp_core::ErrorKind::from_code`, roadmap L15; see Added,
  "Thread control"). `conversation-routing/thread-control` § Errors gives
  it for a service message from a responder that does not own the thread
  ("another app is controlling this thread now"), idle threads included;
  it was `Unknown`. It now has the kind of the inbox's local refusal
  (`ValidationError::thread_owned_elsewhere()`), so branching on
  `ErrorKind::ThreadOwnedElsewhere` matches both; still not retryable,
  and `meta_whatsapp_rs::inbox::is_thread_owned_elsewhere` still matches
  the local refusal only. The same table's `2494191` (a `take` by a
  caller that is not the escalation partner) stays `Unknown`: not
  `Permission`, which is the token's permissions or asset access. Tests:
  `metas_ownership_refusal_has_the_local_refusals_kind`,
  `classification_table_spot_checks` (`meta-whatsapp-core`).
- **Behaviour change (the service) — Graph error `131070` is answered
  `409 thread_owned_elsewhere`** (`meta-whatsapp-server`, from the
  library change above; it answered `502 unknown`), the code the inbox's
  local refusal already had (`docs/design/server.md` §5.2 now names
  `131070`). Tests: `each_kind_answers_its_code_and_no_meta_text`,
  `a_local_refusal_answers_its_kinds_code_and_status`.
- **`ThroughputUpgrades` takes any `RateLimiter`** (`meta-whatsapp-bot`,
  roadmap B2b): it raises a number's rate through
  `RateLimiter::raise_rate` instead of the `TokenBucket`'s own, so a
  `KvRateLimiter` takes an upgrade for every replica.
  `ThroughputUpgrades::new` is generic over the limiter
  (`Arc<L: RateLimiter>`: an `Arc<TokenBucket>` passes as before) and
  `ThroughputUpgrades::shared` takes an `Arc<dyn RateLimiter>` (an
  `Arc<TokenBucket>` argument coerces to it). `ThroughputUpgrades::observe`
  now also fails when the limiter does (a `KvRateLimiter` whose store is
  down), raising nothing; a `TokenBucket` never fails.
- **Breaking — `ConnectCall` has two more fields**
  (`meta_whatsapp_client::calling`, roadmap L14; see Added, "Call
  recording and transcription"): `recording: Option<CallRecording>` and
  `transcription: Option<CallTranscription>`. Its fields are public, so
  a struct literal that names every field stops compiling.
  `ConnectCall::new` sets both to `None` and the request is unchanged
  when they are. **Upgrade:** add `recording: None, transcription: None`
  to the literal, or build it as
  `ConnectCall::new(to, sdp).biz_opaque_callback_data(data)` (or a
  literal ending in `..ConnectCall::new(to, sdp)`), which later fields
  do not break. `ConnectCall` stays exhaustive: OPEN_QUESTIONS #28 keeps
  `#[non_exhaustive]` off request types.
- **Breaking — numeric ids are checked when they are built**
  (`meta_whatsapp_core::ids`, roadmap L20c, decided as OPEN_QUESTIONS
  #20, now closed). `AppId`, `BusinessId`, `WabaId`, `PhoneNumberId`,
  `MediaId`, `TemplateId`, `ProductItemId` and `ProductSetId` are the
  ids Meta documents as numeric strings (the last two in the Catalog
  API's field tables); their `new` now returns `Result<Self, ValidationError>` and
  refuses anything but 1 to 64 ASCII digits (`ids::MAX_NUMERIC_ID_LEN`,
  `ids::is_numeric_id`; 64 is the service's existing cap, Meta states
  none), with the error on the type's `FIELD` (`app_id`, `business_id`,
  `waba_id`, `phone_number_id`, `media_id`, `template_id`,
  `product_item_id`, `product_set_id`) and the
  refused value not repeated. `FromStr` fails with the same
  `ValidationError` (it was `Infallible`), and `TryFrom<&str>` and
  `TryFrom<String>` replace `From`. So an id holding `/`, `?`, `#` or
  `..` is refused before any request is built. **Parsing never checks:**
  `Deserialize` keeps an id as Meta sent it, so a response or webhook
  with an id of another shape still parses, and the new
  `new_unchecked` does the same for an id that arrives as a plain string
  (the library uses it for Meta's values, such as webhook entry ids and
  `debug_token` targets, and for rows read back from a store). Such an
  id is still one percent-encoded path segment, and the endpoint modules
  keep their own checks (empty, `.` and `..` segments; digits where a
  page asks for them), which now guard unchecked ids. Every other id
  type stays opaque and takes any string: BSUIDs (`UserId`), group ids,
  message ids, Flow ids, QR codes, call ids, upload sessions and
  handles, credit lines, allocation configurations, funding ids, system
  users, verification submissions, bot ids, template group ids, catalog
  ids, business profile ids, signups and `wa_id`s; a group id holding
  `/` is sent as one segment with `%2F`. Some of these are digits in
  Meta's examples (Flow, catalog and template group ids among them), but
  no page states their shape, so they stay opaque (the follow-up is
  recorded in roadmap L20c). Upgrading: build a numeric id
  with `WabaId::new("102290129340398")?` (or `"…".parse::<WabaId>()?`)
  where a string was passed: `client.messages`, `media`, `waba`,
  `business`, `templates`, `flows`, `marketing`, `signups`, `product`,
  `product_set` and every other family that takes one,
  `ListProductSets`'s `ancestor_id` and `parent_id`,
  `AppCredentials::new`,
  `OtpService::new`, `ConversationKey::new`, `IdentityLink::new`,
  `StoredBusinessToken::new` and its `business_id` and
  `phone_number_ids`, `LaunchOptions::pre_verified_phone_ids` and
  `waba_ids`, `TemplateGroupCreate::new`, `OutboundMessage::messaging_account_id`,
  `MediaSource::id`, `Header::image_id` and the like. Placeholder ids
  such as `"WABA_ID"` no longer build: use digits. An id read back from
  your own database takes `new` (which refuses one stored before this
  check) or `new_unchecked` (which keeps it). No stored data changes:
  the token vault, its credit ledger, the conversation stores and the
  service's tables read ids back unchecked, so a record written under a
  non-numeric id still opens. The service checks a Graph id as before
  (its `graph_id` now runs `is_numeric_id`, plus its own rule that an id
  does not start with `0`, decision D4); a `{pn}` or `{waba_id}` that is
  not numeric is `404 not_found` as before, since nothing bound matches
  it; a message's media `id` in a body is passed on as given, as
  before; `openapi/v1.json` is unchanged. One startup check is
  stricter: a `WA_APP_ID` of more than 64 digits is now refused. In the
  `cms_inbox` example, `Tenants::tenant` takes the ids as strings and
  refuses one that is not numeric, and a non-numeric `{phone_number_id}`
  is `403` as before.

- **Breaking — a product-card carousel template is created with exactly
  two cards** (`meta_whatsapp_client::templates`, roadmap L20e, decided
  as OPEN_QUESTIONS #22, now closed). Meta's page
  (`catalogs/product-card-carousel-template-messages`) says: "Define only
  two product cards when you create the template. An approved template
  with two product cards can be used to send up to 10 cards in a
  template message." `TemplateDefinition::validate`, and so
  `Templates::create`, now refuse a carousel whose cards carry a
  `PRODUCT` header unless it has exactly two cards, with an
  `Error::Validation` on `components[<i>].cards` before any request;
  until now they accepted 2–10. Media-card carousels keep their 2–10;
  `TemplateEdit::validate` (an edit of an existing template's
  components, for which the page states no count) keeps 2–10 for both
  kinds; a send (`TemplateMessage::carousel`) is still checked for at
  most 10 cards of either kind. The service's
  `POST /v1/wabas/{waba_id}/templates` runs the same check: such a
  definition is now `422 invalid_request` with `field`
  `components[<i>].cards`, and nothing reaches Meta (no change to
  `openapi/v1.json`). Upgrading: create a product-card carousel
  template with two cards, then send it with as many as you need, up
  to 10. Templates already created are untouched: sending or editing
  one with 3–10 cards is checked as before.

- **Breaking — `PhoneNumberSettings::payload_encryption` is typed**
  (`meta_whatsapp_client::phone_numbers`, roadmap L26): an
  `Option<PayloadEncryption>` instead of an `Option<serde_json::Value>`
  (see Added). Code that read the raw JSON reads the fields instead
  (`status`, `client_encryption_key_fingerprint`,
  `cloud_encryption_key`); serializing `PhoneNumberSettings` writes the
  same keys as before. Every field of `PayloadEncryption` is optional,
  `status` too although the schema requires it, so any object Meta
  sends there still parses; a `payload_encryption` that is not an
  object, or a field of the wrong JSON type, now fails `settings()`
  where the raw JSON did not. No code in this repository read the
  field.

- **Breaking — the Flows API's capability links are `SecretUrl`s**
  (`meta_whatsapp_client::common::SecretUrl`, re-exported as
  `flows::SecretUrl`), not `String`s, so their `Debug` hides what opens
  them (see Security): `FlowPreview::preview_url` (and so
  `FlowDetails::preview`), whose `token` opens the Flow's preview, and
  `FlowAsset::download_url`, now an `Option<SecretUrl>`, a signed CDN
  link that gives the Flow JSON to anyone holding it. **Upgrade:** read
  a link with `preview.preview_url.expose_secret()` (a `&str`, credential
  included) where you read the `String`, and
  `asset.download_url.as_ref().map(SecretUrl::expose_secret)` where you
  read the `Option<String>`; build one with `SecretUrl::new(…)`.
  `Serialize` and `Deserialize` are unchanged: each field is still the
  whole link as a JSON string, so stored values read back as before.
  `SecretUrl` has no `Display`, `Deref` or `AsRef<str>` on purpose. No
  code in this repository read either field outside the client's tests.

- **The Graph API's Business Use Case rate limits are `RateLimited`**
  (`meta_whatsapp_core::ErrorKind::from_code`). The error code table of
  `graph-api/overview/rate-limiting` gives `80008` for the WhatsApp
  Business Management API, `80009` for Catalog Management and `80014` for
  Catalog Batch; they were `Unknown`, so a throttled catalog read (the
  commerce module's, PR #48) or WABA read failed at once and was not
  classified as throttling. They are now `RateLimited`
  (`is_retryable()`), so `RetryPolicy` retries an idempotent request
  (a GET, or a POST marked idempotent) on them, within its budget, as on
  `4` and `80007`, and `Error::may_have_been_sent` is now `false` for
  them on any status (it was `true` on a 5xx). A request that is not idempotent is
  still not resent on them: `Error::may_resend` excepts them
  (`GraphApiError::BUSINESS_USE_CASE_LIMITS`,
  `GraphApiError::is_business_use_case_limit`, both new), since Meta's
  wait is in minutes (the `X-Business-Use-Case-Usage` header's
  `estimated_time_to_regain_access`, which the library does not read)
  and its advice is to stop calling until then. The table's other codes
  (`80000`–`80006`: Ads, Pages, Instagram, Custom Audience, LeadGen,
  Messenger) are for APIs the library does not call and stay `Unknown`;
  none of the three is a WhatsApp error code (`support/error-codes`).
  Tests: `business_use_case_throttles_are_rate_limited`,
  `a_throttled_catalog_read_is_retried`, `a_throttled_post_is_not_resent`
  (`meta-whatsapp-client`), `classification_table_spot_checks`,
  `may_resend_only_what_meta_provably_refused` (`meta-whatsapp-core`).

- **Behaviour change (the service) — a Graph API Business Use Case limit
  is answered `429 rate_limited`** (`meta-whatsapp-server`, from the
  library change above). A route Meta refuses with `80008`, `80009` or
  `80014` answered `502 unknown` with `retryable: false`; it now answers
  `429 rate_limited` with `retryable: true` and, on Meta's usual 4xx,
  `may_have_been_sent: false`, as Meta's other throttling codes do
  (`docs/design/server.md` §5.2 names the codes). There is no
  `Retry-After` on it: the library does not read Meta's wait
  (`X-Business-Use-Case-Usage`, minutes), and the service forwards no
  `Retry-After` of Meta's for any Graph error; it sets one only for its
  own limits. A client should back off for minutes, not seconds. The
  other codes of Meta's table (`80000`–`80006`) still answer
  `502 unknown`. `openapi/v1.json` is unchanged. Test:
  `a_business_use_case_limit_is_rate_limited` (`tests/errors.rs`).

- **Breaking (the service's crates) — the service is composed from a
  `Backend` alone** (roadmap S4, parity row 112; `meta-whatsapp-server`
  and `meta-whatsapp-server-core`, both `publish = false`), so a backend
  an integrator brings is served as the in-tree ones are, with no change
  to the server. `state::AppState::from_backend(Arc<dyn Backend>,
  VaultKeys, Client, Inbound, Metrics, Settings)` is the state's only
  constructor: it builds the token vault on the bundle's `KvStore` and
  the webhook pipeline on its `KvStore`, `ConversationStore`, `Outbox`
  and records. `AppState::new` and `with_settings` are gone (they took a
  store, a vault and a pipeline each on a store of the caller's choice),
  `from_backend` no longer takes a `&dyn Backend`, a `TokenVault` and a
  `VerifyToken`, and `events::Inbound::new` takes the app secrets and the
  verify token, no store (`with_clock` is unchanged). `serve::serve_with(config,
  Arc<dyn Backend>)` and `serve::serve_until` (the same, until a
  shutdown future of the caller's) migrate the backend unless
  `WA_SERVER_MIGRATE=skip`, serve, run housekeeping and close it;
  `serve::serve_from(config, factory)` opens the backend a factory
  gives for `config.storage` first, and `serve::serve(config)` is it
  with the in-tree factory. Housekeeping moved to the core:
  `meta_whatsapp_server_core::housekeeping::run(backend, retention,
  every, stop)` and `round(&dyn Backend, retention)` replace
  `serve::housekeeping` and `serve::round`, which took the outbox, the
  idempotency records and an optional `serve::Sweep` (gone; a round
  always takes the backend's leader lock, as `serve` always did).
  `serve::backends(config)` is replaced by `serve::BackendFactory` (the
  in-tree `serve::BuiltinBackends`: Postgres, memory) and
  `serve::open(factory, storage, migrate)`; the command line opens every
  backend through one (`cli::run` with the in-tree one, `cli::run_with`
  with an integrator's), and the `migrate`, `admin …` and `vault rotate`
  commands close it when done. The `memory storage: everything is lost
  on restart` warning is logged for any process-local backend, after the
  vault and Graph endpoint warnings, as before. No change to the HTTP
  API: `openapi/v1.json` is byte-identical. The server's
  `tests/composed.rs` serves the API over a `Backend` defined in the
  test, and UI tests (`tests/visibility/fail/app_state_from_loose_ports.rs`,
  `app_state_new.rs`, `inbound_stores.rs`, `app_state_backend.rs`) pin
  that loose ports do not compose a state and that the state's backend
  is crate-private. Housekeeping's `run` takes a zero interval as one
  millisecond (`tokio::time::interval` panicked on it), and once its
  `stop` completed it starts no round, even with a tick due. The review
  fixed a race older than S4: `serve` registered its `SIGTERM` and
  `SIGINT` handlers only once both listeners were spawned, so a
  `SIGTERM` that came as they started answering ended the process with
  signal 15 rather than shutting it down; the handlers are now
  registered before the listeners are bound. **Upgrade** (code calling
  the service's crates): wrap your stores in a `Backend` (or use
  `store::MemoryBackend`, `PgBackend`) and build the state with
  `AppState::from_backend(Arc::new(backend), vault_keys, client,
  Inbound::new(app_secrets, verify_token)?, Metrics::new(), settings)`,
  passing the `VaultKeys` where a `TokenVault` was (the vault is built
  on `backend.kv()`) and `Settings::default()` where `new` was called;
  `serve::backends(&config)` is `serve::open(&BuiltinBackends,
  &config.storage, config.migrate)`; `serve::housekeeping(outbox,
  idempotency, Some(sweep), retention, every, stop)` is
  `housekeeping::run(backend, retention, every, stop)` and
  `serve::round(outbox, idempotency, Some(&sweep), retention)` is
  `housekeeping::round(&*backend, retention)`. A round without a sweep
  (`None`: no leader lock) has no replacement: a round always takes the
  backend's `LeaderLock` (in one process, `MemoryLeaderLock`). To serve
  a backend of your own, call `serve::serve_with(config,
  Arc::new(backend))`, or run the whole command line on it with
  `cli::run_with(cli, &factory)`, `factory` a `serve::BackendFactory`
  of yours.
- **The admin operations are the service core's** (roadmap S5a;
  `meta-whatsapp-server-core` and `meta-whatsapp-server`, both `publish =
  false`), so another API adapter calls the same services the axum one
  does. `meta_whatsapp_server_core::admin::Admin`, opened with
  `Admin::new(&authorizer, &admin_caller)` (refused, `403 forbidden`,
  for an `AdminCaller` another `Authorizer` made), runs every
  `/v1/admin` operation over that `Authorizer`'s records, vault and
  Graph client, taking the request's values as it carried them and
  answering domain values (`Tenant`, `Listing`, `admin::Minted`,
  `admin::Attached`, `admin::HeldWaba`, `VaultRotation`) or a
  `ServiceError`: tenants, their deletion, keys, platform keys,
  attaching a WABA (decision D4, the listing capped at
  `admin::MAX_WABA_NUMBERS`, bind, store, subscribe), reading and
  unbinding a binding, the vault's rotation. Audit events come from the
  core (`meta_whatsapp_server_core::audit`: target `audit`, the same
  fields), and failed Graph calls are reported to an
  `observe::Observer`, which the server's `metrics::Metrics`
  implements. `admin::mint`, `admin::MintError`, `admin::allowed_tenants`
  and `admin::is_valid_name` (no capability: the command line's
  bootstrap) and `authz::OwnedWaba::forget_or_busy` are new in the core;
  the server's `api::admin::{mint, MintError, MAX_WABA_NUMBERS}` and
  `telemetry::{audit, tenant_audit, Subject}` are now re-exports of
  them, with the same signatures. The conformance suite gains `admin`
  (in `conformance::run`): with no HTTP layer, attaching a WABA another
  tenant holds is refused with nothing stored, subscribed or shared, on
  every backend that runs the suite. No change to the HTTP API: every
  status, body and audit event is as before, and `openapi/v1.json` is
  byte-identical. **Upgrade** (log filters): the lines that moved with
  the logic now carry the core's module as their target, not the
  server's: `meta_whatsapp_server_core::admin` for "tenant deletion kept
  finding WABAs", "Meta listed more numbers on a WABA than attach
  binds", "unbinding a WABA Meta did not unsubscribe the app from" and
  "unbound a WABA without a usable token", and
  `meta_whatsapp_server_core::authz` for "the WABA's token or binding
  changed while it was being forgotten" (on a tenant's own disconnection
  too). A `RUST_LOG` directive `meta_whatsapp_server=…` still matches
  them (`EnvFilter` matches a target by its text's prefix), but one
  naming the old module (`meta_whatsapp_server::api::admin`,
  `meta_whatsapp_server::auth`) no longer does: name
  `meta_whatsapp_server_core::admin` or `::authz` instead. A JSON log's
  `target` changes the same way; the audit events keep the target
  `audit`.
- **Idempotency and the messages are the service core's** (roadmap S5b;
  `meta-whatsapp-server-core` and `meta-whatsapp-server`, both `publish =
  false`). `meta_whatsapp_server_core::idempotency::run(&keeper,
  &authorizer, &caller, key, &fingerprint, operation)` runs an operation
  under an `Idempotency-Key` and answers an `idempotency::Answer` (a
  status, a body, and `replayed()`) or a `ServiceError`, for a `Caller`
  its `Authorizer` admits (another's is `403 forbidden`, before the key
  is read); `idempotency::Keeper` holds the records, the lease, the
  expiry and the error renderer. `meta_whatsapp_server_core::messages`
  holds the send request free of utoipa (`SendMessage` and its objects),
  `refuse_unsupported`, `message` (the checked `OutboundMessage`),
  `recipient`, `is_e164` and `E164_MAX_DIGITS`, and the `Messages`
  service on an `OwnedNumber`, opened with `Messages::new(&authorizer,
  &owned_number)` (refused, `403 forbidden`, for a number another
  `Authorizer` made: the new `Authorizer::admit_number`, beside `admit`
  and `admit_admin`), with `send` (answering `messages::Accepted`) and
  `mark_read` (with or without the typing indicator).
  `meta_whatsapp_server_core::request::meta_object` (a Meta object read
  with no key dropped) moved from the server's `api::common`, which wraps
  it. `observe::Observer` gains a required method, `idempotency(outcome)`
  (a repeat that met a key's record; `()` and the server's `Metrics`
  implement it, the latter as `wa_server_idempotency_total`). The
  conformance suite gains `messages` (in `conformance::run`): with no
  HTTP layer, a scripted timeout reports `may_have_been_sent` and the
  same key replays it with no second request, a `131047` releases its
  key, another `Authorizer`'s caller is refused (with a key or without
  one), and what the metrics count is told to the `Observer`; the
  services open only on their own `Authorizer`'s number, and marking
  read sends Meta's request (a blank id refused first, the typing
  indicator when asked), on every backend that runs the suite. In the
  server, `idempotency::run` (crate-private)
  takes the `Caller` instead of a `TenantId`, the request types of
  `api::messages` are converted into the core's, and
  `api::messages::MessageType::ALL` is removed (the list is the core's
  `messages::MessageType::ALL`). No change to the HTTP API: every
  status, body, header (`Idempotent-Replayed`) and metric is as before,
  and `openapi/v1.json` is byte-identical. No log line changes target:
  the handlers that moved logged nothing of their own. The review added
  the tests that pin what moved: the metrics a send, a read receipt and
  a repeat count (`wa_server_idempotency_total` by outcome,
  `wa_server_graph_errors_total` by code, a replayed error's code on
  `wa_server_http_requests_total`), a kept answer expiring after the TTL
  and not the lease, a blank message id refused on the read route, and
  every field of a send's objects and of the accepted message carried
  through the conversion. **Upgrade** (code implementing the core's
  `observe::Observer`): add `fn idempotency(&self, outcome: &'static
  str)`, an empty body to count nothing (as `()` does), or your metrics'
  counter of repeats by outcome.
- **The numbers and the templates are the service core's** (roadmap
  S5c; `meta-whatsapp-server-core` and `meta-whatsapp-server`, both
  `publish = false`). `meta_whatsapp_server_core::numbers` holds
  `Numbers` on an `OwnedNumber`, opened with `Numbers::new(&authorizer,
  &owned_number)` (refused, `403 forbidden`, for a number another
  `Authorizer` made), with `details` (`numbers::NumberDetails`, the
  fields `NUMBER_FIELDS`), `profile` and `update_profile` (a
  `numbers::ProfileChange`, answering `numbers::BusinessProfile`; the
  fields `PROFILE_FIELDS`), and `Waba` on an `OwnedWaba`, opened with
  `Waba::new(&authorizer, &owned_waba)` (refused likewise, through the
  new `Authorizer::admit_waba`, beside `admit_number`), with
  `disconnect`. `meta_whatsapp_server_core::templates` holds the cache
  (`TemplateCache`, `TEMPLATE_CACHE_ENTRIES`, `TEMPLATE_CACHE_PER_WABA`),
  `TEMPLATE_FIELDS`, `definition` (a creation's body read with no key
  dropped and checked against every documented limit), the answers
  (`Template`, `TemplatePage` with Meta's raw cursor as `next_after`,
  `TemplateCreated`) and the filter (`TemplateFilter`), and `Templates`,
  opened with `Templates::new(&authorizer, &caller, &owned_waba, &cache)`:
  it admits both the `Caller` and the WABA (`403 forbidden` for another
  `Authorizer`'s) and opens only on a WABA of that caller's own tenant
  (`404 not_found` otherwise), with `list`, `get`, `create` and
  `delete`. `request::graph_id` and `request::typed_graph_id` (a Meta
  object id checked before it reaches a Graph path) moved from the
  server's `api::common`, which wraps the typed one for the media
  routes; the server's `api::common::meta_object` wrapper is gone (the
  core's `templates::definition` reads the body). The conformance suite
  gains `templates` and `numbers` (in `conformance::run`): with no HTTP
  layer, tenant B's caller on tenant A's template id is not found with
  zero vault reads (A's WABA refused at step 4, A's capability refused
  by `Templates::new`, A's id looked for in B's own WABA and not found,
  nothing deleted, A's vault record never read), another `Authorizer`'s
  caller or capability is refused, and the number and template services
  send Meta's documented requests (the cache and its invalidation, by a
  creation or deletion Meta refuses too; the lookup's 5-page cap; the
  empty profile change that only reads; Meta's `details` on the number
  services' errors; the disconnection that deletes nothing until Meta
  unsubscribed the app). In the server,
  `api::templates::TemplateCache`, `TEMPLATE_FIELDS`,
  `TEMPLATE_CACHE_ENTRIES`, `TEMPLATE_CACHE_PER_WABA` and
  `api::numbers::NUMBER_FIELDS`, `PROFILE_FIELDS` are re-exports of the
  core's; `auth::OwnedWaba` gains a crate-private `capability()`, as
  `OwnedNumber` has; `GET /v1/wabas/{waba_id}/templates/{id}`'s handler
  takes the `Caller` too (the extractor it already ran). No change to
  the HTTP API: every status, body, field, `retryable`, header
  (`Idempotent-Replayed` on a creation) and metric is as before, the
  template cache's TTL (`Settings::template_cache_ttl`, 60 seconds) and
  invalidation too, and `openapi/v1.json` is byte-identical. The one log
  line that moved (a template id not found in the first pages of its
  name's templates) keeps its target, `meta_whatsapp_server::api::templates`;
  the template deletions' audit events keep `audit`. New: tests that
  pin what the handlers hand the core, Meta's failures on every number
  and template route counted by code (`wa_server_graph_errors_total`).
  No new trait method: nothing to upgrade for an `Observer` or a
  backend of your own (its `RecordStore` now also meets the new suites
  through `conformance::run`: `unbind_waba_if` and `set_waba_status_if`
  as their contracts already said).
- **The media are the service core's** (roadmap S5d;
  `meta-whatsapp-server-core` and `meta-whatsapp-server`, both
  `publish = false`). `meta_whatsapp_server_core::media` holds `Media` on
  an `OwnedNumber`, opened with `Media::new(&authorizer, &owned_number,
  MediaSlots { transfers, streams })` (refused, `403 forbidden`, for a
  number another `Authorizer` made), with `transfer_slot` (an upload's
  slot of the number's tenant's share, taken before its body is read),
  `upload` (an `Upload`, made only by `Upload::new`: the type, the size
  and the inert file name checked before any request; answering
  `Uploaded`), `download` (within `DownloadLimits`, made only by
  `DownloadLimits::parse` or `::new`, within the caps; answering
  `Downloaded`: the content type, Meta's SHA-256, and a `DownloadBody`,
  the whole verified file or a `MediaStream`) and `delete` (looked up
  first, as the number's media). `MediaStream` is a `futures::Stream` of
  the library's `Bytes`, with no HTTP framework: one chunk held back, it
  yields `StreamStopped::Integrity` instead of the last chunk on a digest
  mismatch (`TooLarge` past `max_bytes`, `Failed` on a failure), and
  holds its slot until dropped. `checked_type`, `filename`,
  `upload_cap` and `MAX_WHOLE_DOWNLOAD` moved from the server, whose
  `api::media::MAX_WHOLE_DOWNLOAD` is a re-export; the server keeps the
  multipart reading (its framing budget, the per-kind cap applied as the
  file streams in), the OpenAPI types, `X-WA-SHA256` and the headers, and
  renders the core's stream as the body (its error aborts the
  connection). The server's crate-private `api::common::typed_graph_id`
  wrapper is gone (the core checks the media id). The core gains `bytes`
  and `base64` as direct dependencies (both already in the library's
  graph: no new crate in `Cargo.lock`); the server's `base64` is a
  dev-dependency now. The conformance suite gains `media` (in
  `conformance::run`): with no HTTP layer, a download through the core's
  stream ends before its last chunk on a digest mismatch, passes the file
  on while it arrives (one chunk held), stops past `max_bytes`; a whole
  download answers no byte of a tampered file; the reported size, the
  digest and Meta's URL are checked before the download (a URL off
  `lookaside.fbsbx.com` is `502 upstream`, the token never sent there);
  another node's or a refused media id is `404` with nothing deleted;
  the upload and deletion send Meta's documented requests; another
  `Authorizer`'s number is refused; a slot of the tenant's share comes
  first; no failure or odd chunking (empty chunks, a connection cut
  mid-file, one chunk, none) yields the last chunk unverified, every
  failure gives its slot back, and a `190` from Meta's media URL marks
  the number. No change to the HTTP API: every status, body, field, header
  (`Content-Type`, `Content-Disposition: attachment`, `X-WA-SHA256`,
  `nosniff`, the sandboxing `Content-Security-Policy`,
  `Idempotent-Replayed` on an upload's replay), slot and metric is as
  before, and `openapi/v1.json` is byte-identical; the download's
  handler no longer names the `Caller` (its `OwnedNumber` extractor runs
  the same one first). The three log lines that moved (a stream stopped,
  with its reason; Meta's digest unusable; Meta's URL refused by the
  library's host allow-list) keep their target,
  `meta_whatsapp_server::api::media`. No new trait method: nothing to
  upgrade for an `Observer` or a backend of your own.
- **The webhook pipeline is the service core's** (roadmap S5e;
  `meta-whatsapp-server-core` and `meta-whatsapp-server`, both `publish =
  false`). `meta_whatsapp_server_core::inbound` holds `Inbound` (the app
  secrets, the verify token and the clock; moved from the server, whose
  `events::Inbound` re-exports it with the same `new` and `with_clock`;
  its `clock()` is public now) and `Pipeline`, built with
  `Pipeline::new(inbound, &dyn Backend, Arc<dyn Observer>)` on the
  bundle's `KvStore` (dedup leases), `ConversationStore` (the inbox),
  `Outbox` and records (routing), as the server built it before.
  `Pipeline::deliver(signature, body)` checks the signature against every
  app secret before a turn to record is taken or any store touched, then
  runs the library's `WebhookHandler` (3 MiB, parse, each event under its
  dedup lease) into the service's sink (route by the records, the inbox
  when owned, the outbox row), and answers `inbound::Delivered` (the
  library's `DeliveryReport`: `200`) or an `inbound::Refused`
  (`Unauthenticated`, `Busy`, `TooLarge`, `InFlight`, `Failed`) with its
  status and metric label (`status()`, `outcome()`; `DELIVERED` for a
  recorded one). `MAX_WEBHOOK_BODY_BYTES`, `MAX_DELIVERIES_RECORDING` and
  `RECORDING_WAIT` moved with it (the server's `events` re-exports
  them); `MAX_DELIVERIES_IN_FLIGHT`, `BODY_READ_TIMEOUT`, the rejection
  log and the handlers stay the server's. The sink is private to the
  core (a UI case, `tests/visibility/fail/inbound_sink.rs`, pins it): the
  server's public but unusable `events::ServiceSink` (no constructor, no
  public method) is gone. The core gains `anyhow` as a direct dependency
  (already in the library's graph: no new crate in `Cargo.lock`), and its
  test builds the facade's `memory` feature. The conformance suite gains
  `webhooks` (in `conformance::run`): with no listener, M1.2's routing
  cases through the pipeline (an unowned number's event, a number under
  another WABA than Meta says, a payload naming a tenant, a replay and
  an unbound WABA's event are operator-only; each tenant polls exactly
  its own, the inbox holds only an owned number's message), an event
  dated before its binding or seen past the replay window operator-only
  (each check on its own), a number moved while its event records
  reaching neither tenant, the signature checked before any store is
  touched or a turn waited for (a forged non-JSON body never becoming an
  `unparsed` row), at most `MAX_DELIVERIES_RECORDING` deliveries
  recording (another waits with no lease claimed; its `503 busy` after
  `RECORDING_WAIT` is `webhooks::a_delivery_with_no_turn_is_busy_after_the_wait`,
  on a paused clock, outside `run`), each event
  recorded once under its dedup lease (a held lease `503 in_flight`
  with nothing recorded), the answer only once every event is recorded
  (a failed outbox `500`, a busy one `503`, each redelivered once), and
  `unknown` and `unparsed` bodies acknowledged as operator-only rows,
  on every backend that runs the suite. No change to the HTTP API or
  the webhook contract: every status, the order (the signature before
  any parse or store), the dedup lease, every metric and label, and the
  recorded event data are as before (the snapshots under
  `tests/snapshots/event_data/` unchanged), and `openapi/v1.json` is
  byte-identical. The pipeline's log lines keep their target,
  `meta_whatsapp_server::events` (`inbound::LOG_TARGET`), and their
  fields; the handler's keep theirs. **Upgrade** (code implementing the
  core's `observe::Observer`): add `fn webhook_event(&self, event_type:
  &'static str, audience: &'static str)`, `fn webhook_duplicates(&self,
  stage: &'static str, count: u64)` and `fn webhook_failure(&self,
  stage: &'static str)`, empty bodies to count nothing (as `()` does), or
  your metrics' counters of recorded rows by type and audience, of
  duplicates by stage, and of failures by stage.
- **Breaking — the service core's pieces are adapter-neutral** (roadmap
  S6, design D27; `meta-whatsapp-server-core` and `meta-whatsapp-server`,
  both `publish = false`). `meta_whatsapp_server_core::operation::Operation`
  names the sixteen tenant operations by id (the OpenAPI document's
  `operationId`s), and what the core decides about a request follows its
  operation, not how an API adapter spells it:
  - **Rate limits by operation.** `RouteClass::of` takes an `Operation`
    (it took a scope and an HTTP method), and
    `RateLimiter::charge(tenant, operation)` spends the budget of its
    class, answering the class or a `ratelimit::Limited` (its class, its
    wait, and `Limited::error`, the `429 too_many_requests` with
    `Retry-After`); `RateLimiter::check` is crate-private. The server's
    tenant guard resolves a request to its operation
    (`auth::Operations`, from the document: method and route template,
    `HEAD` as its `GET`; `api::tenant_operations`), and `auth::guard`
    takes it as a third argument. `/v1`'s budgets do not move: every
    route keeps its class.
  - **The idempotency fingerprint is the operation and its canonical
    input**, not the request's method and path:
    `idempotency::Fingerprint::send_message(&PhoneNumberId, &body)`,
    `upload_media(&PhoneNumberId, &Upload)` and
    `create_template(&WabaId, &body)` replace `Fingerprint::json(method,
    path, body)` and `Fingerprint::parts`. The number or WABA is the
    decoded id, so a path spelled otherwise (its digits percent-encoded)
    replays the same key; the same key and body on another number, or
    for another operation, is `422 idempotency_key_reused`. A pre-release
    change of `/v1`'s semantics, with a window: **a key claimed before
    the upgrade keeps replaying** the same request (the same path as
    sent, the same body) for as long as its record lives
    (`WA_SERVER_IDEMPOTENCY_TTL` after its claim, 24 hours by default),
    because the HTTP adapter also matches the fingerprint of before
    (`Fingerprint::legacy_v1_json`, `legacy_v1_upload`, added with
    `Fingerprint::or_legacy`; a claim stores the new fingerprint). A
    repeat of an old key under another spelling of its path, and an
    upgraded replica's key repeated on an old one during a rolling
    deploy, are `422 idempotency_key_reused`, never a second send
    ([guide](docs/guides/server.md#idempotency-keys)). The legacy
    fingerprint goes after the first release (roadmap S7). No stored
    data changes shape and nothing needs migrating: the records expire.
  - **Error codes are constants.** `error::ErrorCode` has one constant
    per code (`ErrorCode::NOT_FOUND`), generated with `CODES` and
    `ErrorCode::ALL` from one table, which the core's tests (and the
    service's) hold equal to the design's §5.2; `ServiceError::new` and
    the server's `ApiError::new` take an `ErrorCode` (they took a
    `&'static str` and answered an unknown one `500 internal`), so a
    misspelled code no longer compiles. `ErrorCode::of(&str)` still
    reads a code at run time. The server's utoipa markers are now
    `error::ErrorCodeSchema` and `KnownErrorCodeSchema` (their schema
    names, `ErrorCode` and `KnownErrorCode`, unchanged), and
    `meta_whatsapp_server::error::ErrorCode` is the core's.
  - **The vault's admin writes go through the admin services.**
    `Authorizer::store_token`, `rotate_vault`, `forget_for_admin` and
    `graph_failed_for_admin` are crate-private (each still checks its
    `AdminCaller`); `admin::Admin`, opened with `Admin::new`'s
    admission, is the way to them (`attach_waba`, `unbind_waba`,
    `rotate_vault`). The conformance suite gains
    `capabilities::an_admins_vault_writes_take_an_admitted_admin` (in
    `conformance::run`).
  - `just features` also checks the core's library alone and documents
    it with `conformance`. No dependency was dropped: none of either
    crate's was unused.

  `openapi/v1.json` is byte-identical, and no status or body changed but
  the fingerprint's semantics. **Upgrade:** build a fingerprint with the
  operation's constructor (`Fingerprint::send_message(owned.phone_number_id(),
  &body)`, …) instead of `Fingerprint::json(&Method::POST, uri.path(),
  &body)`, and, in an adapter that served `/v1` before (so that its
  keys replay through the window), add the old one with
  `.or_legacy(Fingerprint::legacy_v1_json(&Method::POST, uri.path(),
  &body))` (`legacy_v1_upload` for an upload); charge a budget with `limiter.charge(tenant, operation)`
  instead of `RouteClass::of(scope, method)` and `check`; write
  `ServiceError::new(ErrorCode::NOT_FOUND)` (and `ApiError::new(…)`)
  instead of `ServiceError::new("not_found")`, and `ErrorCode::of(code)`
  for a code read at run time; open `Admin::new(&authz, &admin)?` and
  call its operations instead of the `Authorizer`'s vault writes; pass
  the guard its `Operations` (`api::tenant_operations()`, or your own
  router's).
- **Breaking — the service is split into the crates its binary composes**
  (roadmap S7, design §2.1 and §8; all `publish = false`, workspace
  members but not default ones). `meta-whatsapp-server` keeps the
  process (`config`, `serve`, `cli`) and composes, by its Cargo features
  `api-axum`, `store-memory` and `store-postgres` (all three default):
  - `meta-whatsapp-server-store-memory` (`MemoryBackend`, `MemoryStore`,
    `MemoryEventStore`, `MemoryLeaderLock`) and
    `meta-whatsapp-server-store-postgres` (`PgBackend`, `PgStore`,
    `PgEventStore`, `PgLeaderLock`, `PgJanitor`, `PgMigrator`,
    `migrate`, `migrations`, `lock_key`, `MIGRATION_LOCK`,
    `MIGRATIONS_TABLE`, `HOUSEKEEPING_LOCK`, and the migration files),
    each running the core's conformance suite in its own tests;
  - `meta-whatsapp-server-http` (`state`, `auth`, `error`, `events`,
    `idempotency`, `listen`, `metrics`, `ratelimit`, `telemetry`, a
    `store` of the core's ports, and `api` with the public router, the
    internal listener's layers, `api::common`, `api::media`, `api::ops`
    and `api::webhooks`);
  - `meta-whatsapp-server-api-axum` (`api`: the `/v1` routes, the
    OpenAPI document and `internal_router`, re-exporting the HTTP
    crate's shared routes).

  `meta_whatsapp_server::{api, auth, error, events, idempotency, keys,
  listen, metrics, model, ratelimit, state, store, telemetry}` are
  re-exports of those, so code naming them still compiles, except:
  `AppState::from_backend` returns `(AppState, Grant)` (it returned the
  state), and `api::internal_router` takes the `&Grant` (it took the
  state): the grant, `meta_whatsapp_server_http::state::Grant`, is what
  an API adapter's routes are served with (the records, the
  authorization order, `Grant::idempotent`), handed only to the state's
  composer, and `OwnedNumber::capability` / `OwnedWaba::capability`
  take it; the state no longer holds its backend (whoever composed it
  closes it); `config::LogFormat` is the HTTP crate's
  `telemetry::LogFormat`; `store`'s backends exist with their feature
  only. Nothing an operator sees changes: `openapi/v1.json` is
  byte-identical and stays at `crates/meta-whatsapp-server/openapi/v1.json`,
  routes, statuses, bodies, metrics and every log line's target
  (`meta_whatsapp_server::<module>`, now named explicitly) are as they
  were, and the migrations moved byte for byte (same versions and
  checksums in `wa_server_sqlx_migrations`, under the same lock), so a
  database migrated by the binary before starts this one with no
  migration run again. A build without `store-postgres` refuses
  `DATABASE_URL` at start, one without `store-memory` refuses memory
  storage, both naming the feature; one without `api-axum` does not
  compile. S6's legacy idempotency fingerprint stays (its removal, after
  the first release, is roadmap M2a's now). **Upgrade:** take the pair
  (`let (state, grant) = AppState::from_backend(…)?;`) and serve
  `internal_router(&grant)`; depend on the new crates directly if you
  want one part (a backend, the HTTP layer) without the rest; for a
  binary without memory storage, `--no-default-features --features
  api-axum,store-postgres`.
- **Breaking — live events are shared as `Arc<WebhookEvent>`, not cloned
  per subscriber** (`meta_whatsapp_webhooks::sse`,
  `meta_whatsapp_adapters::sink::BroadcastSink`; roadmap L21b, decided as
  OPEN_QUESTIONS #31, now closed). A tokio broadcast receiver clones what
  it receives, so every open SSE stream copied every merchant's events,
  multi-megabyte `HistorySynced` bodies included, before its filter
  dropped them. `BroadcastSink<E>` now wraps each delivered event in one
  `Arc` and publishes `Arc<E>`, so every subscriber gets the same
  allocation: `from_sender` takes a `broadcast::Sender<Arc<E>>`,
  `receiver` returns a `broadcast::Receiver<Arc<E>>`, and a
  `BroadcastSubscription<E>` yields `Result<Arc<E>, Lagged>`. `sse` takes
  a `broadcast::Receiver<Arc<WebhookEvent>>`; its filter is still a
  `Fn(&WebhookEvent) -> bool`, and what goes on the wire is unchanged.
  `BroadcastSink<E>` still implements `EventSink<E>` (the port is
  unchanged), and its bound is now `E: Send + Sync + 'static` instead of
  `E: Clone + Send + 'static`: `E` need not be `Clone` any more, but
  must be `Sync`. Upgrading:
  - a channel you create for the sink and `sse`:
    `broadcast::channel::<WebhookEvent>(n)` becomes
    `broadcast::channel::<Arc<WebhookEvent>>(n)` (where the type was
    inferred, nothing changes), and a field or argument typed
    `broadcast::Sender<WebhookEvent>` or `broadcast::Receiver<WebhookEvent>`
    becomes `broadcast::Sender<Arc<WebhookEvent>>` or
    `broadcast::Receiver<Arc<WebhookEvent>>`;
  - code reading a subscription or a receiver gets an `Arc<E>`: method
    calls and field reads go through `Deref` unchanged, and `&event`
    still passes where a `&E` is expected, but a `match` on the event
    matches `&*event` (patterns do not go through `Deref`); a value you
    need owned is `Arc::unwrap_or_clone(event)` or `(*event).clone()`,
    and serializing it with serde goes through the event,
    `serde_json::to_string(&*event)` (serde implements `Serialize` for
    `Arc` only when your build enables its `rc` feature);
  - a test sending on that channel itself sends `Arc::new(event)`, and
    compares what it receives as `*received == expected` (or with
    `Arc::new(expected)`).

- **Breaking — `OnboardingRequest::code` is an `Option<SignupCode>`**
  (roadmap L4): `None` in a request built with the new
  `OnboardingRequest::for_resume` (see Added). `OnboardingRequest::new`
  and `from_event` still take a `SignupCode` and set `Some`; only code
  reading or assigning the field changes (`request.code =
  Some(code)`).

- **App deep links on template URL buttons** (`meta_whatsapp_client::templates`,
  roadmap L24, parity row 155; breaking): `Button::Url` gains
  `app_deep_link: Option<AppDeepLink>`, Meta's `app_deep_link` of
  `marketing-messages/deep-links` (`meta_app_id`, a `u64` written as a
  JSON number, `android_deep_link`, `android_fallback_playstore_url`),
  with `Button::url_with_app_deep_link` to build one. Absent, no key is
  sent. `TemplateDefinition::validate` refuses an empty deep link or
  fallback URL (`Error::Validation` on
  `….buttons[i].app_deep_link.<field>`). **Upgrade:** a `Button::Url { .. }`
  struct literal needs `app_deep_link: None` (or use `Button::url`,
  `url_with_example`), and a pattern naming every field needs it or
  `..`; no construction in this repository's examples or skills used
  one. The service (`POST /v1/wabas/{waba_id}/templates`) now passes a
  definition carrying it to Meta unchanged instead of answering `422`
  on `components[i].buttons[j].app_deep_link`; `openapi/v1.json` is
  unchanged (the definition is Meta's JSON there).

- **A closed customer service window, as Meta reports it** (docs only):
  the messages module, `ErrorKind::CustomerServiceWindowClosed`,
  `CustomerServiceWindow`, the bot's `Ctx::reply`, the `send_message`
  example, the getting-started guide and the send-messages and errors
  skills said a free-form send outside the 24-hour window fails with
  `131047`. Meta may also accept it (`Ok`, a message id) and never deliver
  it, the failure reported later in its `failed` status webhook (a live
  send on 2026-10-26 was accepted and not delivered): they now say both,
  and that an `Ok` is not delivery. Also documented: Meta
  sends its sample template `hello_world` only from its public test
  numbers (`131058` from any other).

- **Credential headers and redirects** (see Security): `GraphRequest::header`
  refuses `Authorization`, `Proxy-Authorization` and `Cookie`
  (`Error::Validation` on the name; use `bearer()` or `oauth()`), and
  accepts a name in any case instead of panicking; the stock
  `ReqwestTransport` returns the 3xx of a redirect that would carry a
  request's credentials (same scheme, host and port) instead of following
  it. A URL with a user name or password is refused on send
  (`Error::Validation` on `url`), token or not, a Graph endpoint
  configured with one included (`GraphEndpoint::custom` still accepts it;
  every request through it fails).
- **The service core's port contracts are right for any backend**
  (roadmap S2; breaking, pre-release, `meta-whatsapp-server-core` and
  `meta-whatsapp-server`). What Postgres guaranteed by accident is a
  requirement of the ports, which the memory backend now meets too, so a
  MongoDB or a CrateStack-models backend cannot follow the traits' text
  without it:
  - **The outbox checks the routing again**: `NewEvent` has a
    `route_guard: Option<RouteGuard>` (a `GuardedBinding`, the number
    under its WABA or the WABA, and the event's date as `not_after`),
    and `Outbox::insert` keeps a row's tenant only while that binding
    still holds it, atomically with the insert; a tenant without a guard
    is operator-only. `NewEvent::meta_time` is gone (the guard's
    `not_after`). `events::owner` returns a `Holder` (the tenant and the
    guard), `Route` has a `guard`, `outbox_row` sets it. The memory
    outbox is always a `MemoryStore`'s (`MemoryStore::outbox`;
    `MemoryEventStore::new` and its `Default` are gone), and checks under
    the store's lock: before, a tenant deleted and created again during
    an insert could receive the event on memory.
  - **Referential rules**: `BindOutcome::NoSuchTenant` (a new variant):
    `bind_waba` to a tenant that does not exist binds nothing (memory
    bound it; Postgres failed with a foreign key's error, now `404
    not_found` on the attach route, as for a tenant missing before), and
    `bind_waba` and `delete_tenant` on one tenant serialize.
  - **Purges take no lock**: `Outbox::purge` returns `u64` (not
    `Option<u64>`), `events::purge_outbox` too, and
    `purge_idempotency_keys` no longer answers `0` for "another replica
    is purging"; the Postgres purges no longer take `HOUSEKEEPING_LOCK`
    in their own transactions. A housekeeping round (`serve::round`,
    new) takes one `LeaderLock` turn for its three purges. `LeaderLock`
    is a lease: `try_exclusive(name, lease)` (was `try_exclusive(name)`),
    ending at release, drop or expiry; `HOUSEKEEPING_LEASE` (5 minutes).
    On Postgres the turn's transaction sets
    `idle_in_transaction_session_timeout` to the lease; its key is still
    `HOUSEKEEPING_LOCK`, so a replica of the previous release and one of
    this take turns during a rolling deploy.
  - **One clock**: the core's `Authorizer` reads key and token expiry
    from an injected `Clock` (`Authorizer::with_clock`, the system clock
    by default); `AppState` hands it the webhook pipeline's
    (`Inbound::with_clock`), so a test moving that clock moves key expiry
    too.
  - **Typed contention**: the outbox reports a lock timeout as
    `StorageError::Busy` (above); `outbox::OutboxBusy` is gone, and the
    webhook pipeline answers `503` for `Busy` from any backend.
  - `NewEvent`, `StoredEvent` and `EventQuery` carry `PhoneNumberId`
    and `WabaId` (were `String`); listings are documented, and tested,
    in byte order.
  - **A capability acts only on what it was made from** (SR-L2, see
    "Security"): `RecordStore` has `unbind_waba_if` and
    `set_waba_status_if`, taking a `BindingEpoch` (`WabaBinding::epoch`);
    `OwnedWaba::forget` returns `Result<bool, _>` (`false`: the token or
    the binding moved, nothing more deleted), and the server's
    `auth::OwnedWaba::forget` too, with `forget_or_busy` answering `503
    storage_unavailable` (retryable) for it on the tenant's disconnect
    and the admin unbind. `OwnedNumber` now reads its WABA's binding
    too, and both capabilities read it again once their token is read:
    a WABA whose binding moved in between makes no capability, `503
    storage_unavailable` (retryable), whatever the vault answered (no
    token included).
  - **After S2's security review** (see "Security"): an event Meta dated
    in the very second its WABA's binding began reaches no tenant, the
    inbox included (`outbox::began_by` compares seconds strictly; on
    Postgres the insert's re-check is `attached_at < to_timestamp(n)`):
    a WABA's first second after an attach delivers to no tenant. A
    contact sync (`app_state_synced`) is dated by its webhook's trigger
    time (`events::meta_time`), so one dated before its binding began
    is operator-only. `OwnedWaba::still_bound` (core, and the server's
    wrapper): the tenant's disconnection and the admin unbind answer
    `503 storage_unavailable` (retryable), and a tenant's deletion skips
    the WABA, when it moved since its capability was made, instead of
    unsubscribing the app with the old holder's token; a tenant's
    deletion no longer answers `503` for a WABA that moved away since
    its listing. `StorageError::Busy`'s docs say a step storing after a
    send is not repeated on it. `Authorizer::store_token` takes the
    tenant the attach bound the WABA to (`store_token(admin, tenant,
    token)`) and follows the port rule: it reads the binding (another
    tenant's: nothing stored, `503`), stores, and reads the binding
    again; moved meanwhile, it takes back exactly its own write and
    answers `503 storage_unavailable` (retryable), where it used to
    leave its token under the other tenant's binding. The attach route's
    other answers are unchanged.

  No change to the HTTP API: `openapi/v1.json` is byte-identical.
- **Breaking — one health status type** (roadmap L9):
  `meta_whatsapp_client::templates::HealthStatus` is now a re-export of
  `meta_whatsapp_client::common::HealthStatus`, shared with phone numbers
  and WABAs. Its `can_send_message` is a `HealthState` (`Available`,
  `Limited`, `Blocked`, or `Other` with Meta's value) instead of a
  `String` (compare with `HealthState::Available`, or read
  `as_str()`), and it gains `entities` (each with `can_send_message`,
  `can_receive_call_sip`, `errors` and `additional_info`). The struct is
  `#[non_exhaustive]` now.
- **The CMS inbox after roadmap L7**: after a customer's call,
  `Inbox::reply` sends free text it refused before. **Behaviour change:
  `Inbox::send` and `Inbox::reply` refuse a service message they sent
  before** while another app owns the thread under Conversation Routing
  (`ErrorKind::ThreadOwnedElsewhere`, nothing sent; turn the check off
  with `ReplyChecks` in the escalation partner's inbox); a bot replying
  through `Inbox::send` gets the same refusal. After a handover to this
  app, the window check lets Meta decide
  (`ReplyChecks::trust_handover`). `InboxSink` writes an identity link for every inbound message
  that carries both `from` and `from_user_id` (one more store write,
  none when the link is stored), and records `calls`, `standby`,
  `messaging_handovers` and `user_id_update` events it ignored before.
  `Inbox::send` now refuses a Direct Send `service` message outside the
  window, as a message without a category (Meta drops it:
  `direct-send/send-utility-and-authentication-messages`); only
  `utility` and `authentication` skip the window check, and a category
  the crate does not know is left to Meta by both checks.
  `Inbox::window_is_open` is the window alone; `Inbox::check_reply` is
  what `reply` decides.

- **Breaking — the `ConversationStore` port change of roadmap L5**: the
  port gains fourteen required methods and four provided ones, so a
  store of your own must implement them and pass
  `conversation_conformance::run`, which checks each part (under each
  `ErasureMode` it offers). The memory and Postgres stores implement all
  of it.
  - `message(phone_number_id, id)`: the lookup by message id, scoped to
    the business number, never another number's (whichever way
    `OPEN_QUESTIONS.md` #33, still open, is answered).
  - `record_window_event` / `window_events`: a `WindowEvent`
    (`WindowEventKind`: a customer's call, a call they accepted, a
    standby message) reopens the customer service window without being a
    message: never history, never the summary, recorded once per number
    and id (#32, #44; the inbox records them in L7).
  - `set_thread_owner` / `thread_owner`: `ThreadOwnership` under
    Conversation Routing (`ThreadOwner`, the role, the app, since when);
    the latest record wins, one of the same second too (#44; L7).
  - `put_contact` / `remove_contact` / `contact` / `contacts`: the
    coexistence address book (`smb_app_state_sync`) as `StoredContact`,
    per number, the latest sync winning (the inbox records it in L8). A
    removal is kept (its key and time, nothing else of the contact), so
    an older `add` arriving after it, a retried delivery, cannot undo it;
    `erase` and `purge_before` delete kept removals.
  - `link_identity` / `identity_links`: an `IdentityLink`
    (`phone_number_id`, `previous`, `current`, `at`: a BSUID or number
    change, as Meta's `user_id_update` names it), stored once per number
    and pair (the inbox records them in L7).
  - `identities(key)`: a person's keys on one number, the closure over
    the synced contacts (key, BSUID, parent BSUID, phone number) and the
    links, never through an empty value (contacts that share an empty
    field are not one person); read only (design D30).
  - `erase_all(phone_number_id, ids)`: erases a person on one number,
    in one step: deletes, not hides, every record keyed by the ids
    (messages of every origin and tombstones, summaries, window events,
    ownership records), the synced contacts and identity links naming
    them and the removals kept under them, and redacts in place
    (`ErasureMode::Redact`, the default: kind `StoredMessage::ERASED`, no
    content, no sender) or deletes (`ErasureMode::Delete`) their
    messages in conversations keyed by someone else, a group's, matched
    by `StoredMessage::sender` (design D31); a group's preview never
    keeps the erased text. Returns what it did (`Erased`). No erasure
    across numbers: a `wa_id` is the same on every number. `erase(key)`,
    provided, is its one-key case; `erasure_mode`, provided, is the
    store's setting (`with_erasure_mode` on both adapters). The rustdoc
    lists what an erasure does not reach (quotes and contact cards in
    other people's messages, the ids of redacted group messages,
    identities nothing connects, the dedup markers, the service's
    outbox, copies, Postgres's remnants, logs, Meta's side) and what
    creates records again after it; an erased tombstone frees its
    message id. `Inbox::identities`, `Inbox::erase` (both refuse a key
    of another number before the store is called) and `Inbox::erase_all`
    (bound to the inbox's number) wrap them (security and privacy
    review of L5: M2, M3, L3, L4).
  - `StoredContact`, `WindowEvent` and `IdentityLink` print no personal
    data in `Debug`: the business number, the times and which fields are
    present (review L1).
  - `purge_before(number or all, cutoff)`: deletes messages, window
    events, ownership records and kept contact removals older than the
    cutoff, and the summary of a conversation whose latest message went
    (`Purged`). Synced contacts and identity links stay: a link outlives
    a retention on purpose, so that an erasure still finds a thread
    under the other identity that is newer than the link (design D35).
  - `retention` / `apply_retention`, provided: a `Retention` set per
    store (design D10: kept by default), taken by
    `MemoryConversationStore::with_retention` and
    `PostgresConversationStore::with_retention`; nothing purges on its
    own, so schedule `apply_retention`.

  **Postgres**: migration 4 adds `wa_window_events`, `wa_thread_owners`,
  `wa_synced_contacts` (names and usernames as UTF-8 bytes, U+0000
  kept; identifiers `TEXT COLLATE "C"`, U+0000 refused) and
  `wa_identity_links`, a nullable `wa_messages.sender` (indexed with the
  business number, written by every insert, back-filled for the inbound
  messages already stored but those whose payload holds U+0000; those,
  and the rows the previous revision writes, get it from the next
  erasure on their number, which reads their payloads in Rust through a
  partial index, `wa_messages_unsent_idx`) and indexes for purge by age.
  It changes no existing column, so the
  previous revision keeps working beside it (writing no sender), but
  its `migrate` then refuses the database (`VersionMissing(4)`): upgrade
  every instance that migrates at startup. The back-fill and the indexes
  make writes to the inbox tables wait, and reads of `wa_messages` too
  (adding the column): on a large inbox, run `migrate`
  from a one-off job. `erase_all` and `purge_before` delete in one
  statement each, under two advisory locks (stable identifiers, design
  D33): `append` and `append_synced` take the business number's lock
  shared and `erase_all` exclusive, so an erasure never leaves a message
  appended concurrently without its summary; purges take a purge lock
  exclusive and erasures shared, so `apply_retention` may run from
  several replicas at once and never deadlocks with another purge or an
  erasure. An instance of the previous revision takes no lock: finish
  the upgrade before erasing. The new table names, the stored names of
  `WindowEventKind` and `ThreadOwner` and the message kinds `revoked`
  and `erased` are stable identifiers (docs/architecture.md). `InboxSink`
  is unchanged: calls, standby messages, ownership and identity links
  are not recorded yet (L7), nor synced contacts (L8).
- **meta-whatsapp-server's domain is a crate of its own,
  `meta-whatsapp-server-core`** (`publish = false`, not a default member;
  no axum, sqlx or utoipa), so the service's API and storage can each be
  swapped. It holds the records and keys (`model`, `keys`), the
  authorization order as services (`authz`: a credential to a `Caller`,
  ownership to an `OwnedNumber` or `OwnedWaba`, still the only way to a
  vault token), event routing, outbox keys, event ids and polling
  (`events`), the idempotency engine, the rate limiter, and the error
  model as data (`ServiceError`, `ErrorCode`, statuses as `u16`), which
  `meta_whatsapp_server::error::ApiError` answers over HTTP. Storage goes
  through its ports: `RecordStore` and `IdempotencyRecords` (the former
  `store::Store`, split; `Store` is now both at once), `Outbox` (the
  former `EventStore`), `LeaderLock`, `Janitor` and `SchemaMigrator`,
  bundled per database as a `Backend`. The memory and Postgres
  implementations stay in `meta-whatsapp-server` (`MemoryBackend`,
  `PgBackend`), and `serve::backends` returns a `Backend` instead of
  `Backends` and its `pool`. No change to the HTTP API: `openapi/v1.json`
  is byte-identical. In code: import `RecordStore` and
  `IdempotencyRecords` to call a concrete store's methods, and `Outbox`
  for `EventStore`; `meta_whatsapp_server::{model, keys}` and the items of
  `events`, `ratelimit`, `idempotency` and `error` keep their paths. One
  change in housekeeping: the library's expired key/value rows are now
  purged under the housekeeping lock too (a `LeaderLock` turn), so two
  replicas never purge them at once. That turn is a transaction of its
  own, so while the sweep runs it holds a second pooled connection besides
  the one `purge_expired` uses. Other signatures that changed:
  `serve::housekeeping` takes `(Arc<dyn Outbox>, Arc<dyn
  IdempotencyRecords>, Option<Sweep>, retention, every, stop)` instead of
  `(Arc<dyn EventStore>, Arc<dyn Store>, Option<PostgresKvStore>, …)`
  (`Sweep` pairs the backend's `LeaderLock` and `Janitor`);
  `state::AppState::new`, `with_settings` and `from_backend` return a
  `Result`, as the core's `Authorizer::new` refuses a Graph client built
  with a token (see "Security", the server core's review, L4); the
  handlers of `api::{admin, numbers, events, messages, media,
  templates}`, with `messages::send`, `templates::list` and `create`,
  and `idempotency::run` are crate-private (see "Security", H1 there),
  as are the helpers of those modules and of `api::common` that nothing
  outside the crate used (`admin::allowed_tenants`,
  `messages::parse_message` and `recipient`, `common::meta_object`,
  `graph_id`, `encode_cursor`, `next_cursor`, `rfc3339`,
  `parse_rfc3339` and `json`; `api::admin::mint` stays public);
  `telemetry::record_tenant` and `record_key` are gone (the core's
  `Authorizer` records `tenant` and `key_id` on the request's span); and
  `keys::MintedKey::generate` fails with the library's `CryptoError::Rng`
  instead of a `getrandom::Error`.
- **The client replays a send refused with `131057`** (the account in
  maintenance, Meta's throughput upgrade) within its retry budget, as
  it does a throttled one: `RetryPolicy::should_retry` for a request
  that is not idempotent is now `Error::may_resend`, which counts
  `131057` on a 4xx as refused before any processing. Nothing else it
  replays changed.
- **The plans of 2026-09-26** (docs only; the owner's directive of that
  day, recorded in AGENTS.md § Decisions and design §10, now titled
  "Decisions", whose anchor moved to `#10-decisions`):
  - `docs/coverage.md` grades a row done only when every endpoint and
    field its pages document is wrapped: rows 1, 3, 9, 10, 12, 13 and 19
    are partial now (they were done), each naming what is missing.
  - Payments (India, Brazil) are in scope, planned last (roadmap P1,
    P2); they were out of scope.
  - Design §1's non-goals are lifted: paced broadcast, scheduled
    messages, the bot framework and the modules once left "on demand"
    are goals, in library crates behind ports (`meta-whatsapp-bot`,
    D28, D29), exposed by the service.
  - The service becomes modular (design §8, D26): a framework-free core,
    swappable backend bundles and API adapters. CrateStack for the API
    and the models is the default once the owner accepts its licence
    (D20 (a), decided by the owner on 2026-11-02: yes); `api-axum`,
    today's `/v1` and `openapi/v1.json`, stays
    permanently as the swap target.
  - M4 is re-scoped to packaging (the image, the TypeScript client, the
    documents route): the move onto CrateStack is the modular split's
    (roadmap S1–S16). M5 is added: routes for the modules parity
    requires (M5a–M5l).
  - D15 is widened (CrateStack for the API and the models, a hybrid
    store) and D18 revised (CrateStack's generated clients are the
    primary contract; `openapi/v1.json` stays with `api-axum`).
  - Legal acts Meta ties to an API call (the In-App Signup terms, the
    max-price agreement) are explicit, audited operator actions, never
    taken automatically; performing one is the deployer's decision.

- **`WebhookEvent::MessageReceived` has a `conversation_context` field**
  (`Option<Box<ConversationContext>>`, serialized only when set), and
  `MessagesValue` and `ViolationInfo` one more public field each: code
  that builds these with a struct literal adds `conversation_context:
  None` (`remediation: None`); a pattern without `..` names it.
  `WebhookEvent` has three more variants (`ThreadControlChanged`,
  `StandbyObserved`, `UserActionReported`) and `ChangeValue` two more
  (`MessagingHandovers`, `Standby`), which a `_` arm already covers: until
  now these arrived as `Unknown`. Their dedup keys change with them, from
  `unknown:{sha256}` to `thread_control_changed:{sha256}` and
  `standby:…`: a delivery stored before this change and retried after it
  is delivered again, once. `fields::Status`, `MessagesValue`
  (`user_actions`) and `Referral` (`reference`) have one more public field
  too (`template_id: None`, `user_actions: Vec::new()`, `reference: None`
  in a struct literal).
- **`WebhookEvent::AccountUpdated::waba_id` is `None` for a
  `PARTNER_APP_INSTALLED` / `PARTNER_APP_UNINSTALLED` without a
  `waba_info`**: it was the entry id, which
  `embedded-signup/app-only-install` shows is the partner's business, not
  a WABA (`entry_id` still carries it). Such an event's dedup key changes
  with it.

- **The `wa-rs-embedded-signup` skill's Solution Partner example** (for
  anyone who copied it): `PartnerAction::CoexistenceDisconnected`,
  `CoexistencePolicy` and `on_coexistence_disconnect` are gone. Every
  `PARTNER_REMOVED` of your solution now revokes at once (#39, closed
  above), and a coexistence one returns
  `PartnerAction::Disconnected { revoked, reconnect_granted }`.
  `on_account_update` takes the WABA → tenant table, and only a
  disconnection the merchant made (`disconnection_info.initiated_by:
  USER`) writes a one-time reconnect grant (`grant_reconnect`) for that
  WABA and its tenant; `reconnect` consumes it atomically in the approval
  and refuses without one, because the re-share opt-in clears the
  business-wide revocation marker. An unshared WABA, an offboarding, a
  `SYSTEM` disconnection (inactivity, enforcement) or unpaid invoices get
  no grant: funding them again is the integrator's explicit call. If you
  kept a grace period from the old `CoexistencePolicy::GracePeriod`,
  replace it with an immediate `revoke_credit_line`; and never pass
  `reshare_after_revocation` unconditionally on a reconnect.
- **Breaking — `WebhookEvent::AccountUpdated` names the right WABA.** Its
  `waba_id` (and `WebhookEvent::waba_id()`) was the entry id, which in
  Meta's examples of every update with a `waba_info` (`PARTNER_ADDED`,
  `PARTNER_REMOVED`, `PARTNER_APP_INSTALLED`, `PARTNER_APP_UNINSTALLED`,
  `AD_ACCOUNT_LINKED`, `MM_LITE_TERMS_SIGNED`) is a business portfolio, not
  the WABA: a `PARTNER_REMOVED` routed by it found no merchant. It is now
  `Option<WabaId>`: `waba_info.waba_id` when the update has a `waba_info`,
  `None` if that names no WABA, and the entry id (as before) for updates
  without one, which is what every such example shows. The entry id is kept
  verbatim in the new `entry_id` field. Because the event's JSON changed,
  the `dedup_key` of an `account_update` delivered before the upgrade and
  redelivered after it differs once. The partner fixtures assert every
  documented `waba_info` field. An event serialized before `entry_id`
  existed reads back the same way (its old `waba_id` becomes `entry_id`,
  the WABA comes from `waba_info`), and an `account_update` that fails to
  parse is `WebhookEvent::Unknown` keyed by its raw `waba_info.waba_id`
  when it has one, not by the entry's business id.
  **Upgrading:** a `match` arm binding `AccountUpdated { waba_id, .. }` now
  binds an `Option<WabaId>` (`None` when the `waba_info` names no WABA):
  handle `None` rather than unwrap it. Rows or tables you keyed by the old
  `waba_id` of `PARTNER_*` events (`PARTNER_ADDED`, `PARTNER_REMOVED`,
  `PARTNER_APP_INSTALLED`, `PARTNER_APP_UNINSTALLED`, `AD_ACCOUNT_LINKED`,
  `MM_LITE_TERMS_SIGNED`) hold a business portfolio id, not a WABA:
  re-key them by the stored event's `waba_info.waba_id` (reading the
  stored event with this revision does it), and look again for merchants
  a `PARTNER_REMOVED` failed to find.
- **Breaking — `ConversationStore` records coexistence history as history**
  (#35, closed above), and revokes are their own method; three
  required methods. `append_synced` stores a batch of messages, each like
  `append` (same id rule across both, same order, same latest-message
  preview; one answer per message), but never moves `last_inbound_at` nor
  the unread count: Meta opens no customer service window for a message
  sent before onboarding, and the merchant read it in the app. `revoke`
  (below, Security) replaces `update_status(.., Deleted, ..)` for
  revokes; a revoke that arrives before its message stores a tombstone,
  a row of the new kind `StoredMessage::REVOKED` (`"revoked"`, this
  crate's own, not a Meta type: no text, `{}` as payload, `Deleted`),
  which is history only: it never moves nor creates the conversation's
  summary (since af5b1f8; from a9593f3, a tombstone newer than the latest
  message took its place in the summary, with no preview, and gave a
  contact with no other message an inbox entry).
  `fill_media_placeholder` gives a stored
  `StoredMessage::MEDIA_PLACEHOLDER` row the media content Meta sends
  later (kind, text, payload; the preview follows when it is the latest
  message), once, on its own business number, and never to a revoked one
  (since af5b1f8). `InboxSink` uses all three, for `HistorySynced` and
  for revokes; the memory and Postgres adapters implement them (Postgres
  without a schema change; a history batch is one statement), and `conversation_conformance::run` checks them, so a
  custom store that treats synced history like live messages fails it.
  Custom stores must implement the three methods. `InboxSink::with_clock`
  is new. Upgrading back-fills nothing: rows and summaries recorded
  before stay as they were written. Synced history recorded through
  `append` (from a3582b8 until 6d50701) keeps the unread count it added
  (until the next `mark_read`) and the `last_inbound_at` it moved; a
  placeholder whose content arrived then stays a placeholder (Meta does
  not send the content again); a message a revoke of the other direction
  marked `Deleted` before a9593f3 stays `Deleted`; a summary a tombstone
  moved before af5b1f8 keeps that until a newer message, and one it
  created stays listed.
- **Breaking — one type per concept** (finding 9 of the conventions
  review, not an `OPEN_QUESTIONS.md` entry):
  `wa_client::common` defines `MediaSource`, `FlowAction` and
  `QualityRating` once; `messages`, `templates` and `phone_numbers`
  re-export them, so the old paths still name them. The Flow message's
  `FlowAction` was a closed `Copy` enum and is now the templates' open one
  (`Other(String)`, case-insensitive, not `Copy`). The phone number's
  `QualityRating` was `Copy` and turned any unknown value into `Unknown`;
  `Unknown` is now only the documented `UNKNOWN`, anything else is
  `Other(String)`. The template's `QualityRating` now reads `NA` as
  `NotApplicable` (it was `Other("NA")`). `flows::endpoint::FlowAction`
  (why WhatsApp called a Flow endpoint: `Ping`, `Init`, `Back`,
  `DataExchange`) is now `flows::endpoint::EndpointAction`, so it no
  longer shares a name with `common::FlowAction`. `marketing::OnboardingRequest` (the Intent API's
  answer) is now `marketing::OnboardingRequested`, so it no longer shares a
  name with `embedded_signup::OnboardingRequest`.
- **Breaking — typed ids** (finding 17 of the conventions review):
  `FlowButton::flow_id`
  is an `Option<FlowId>` and `FlowButton::by_id` takes `impl Into<FlowId>`;
  `FlowMedia::media_id` is a new `FlowMediaId` (a Flow upload's UUID, not a
  Graph `MediaId`); `TemplateGroupAnalyticsQuery::template_group_ids` and
  `TemplateGroupDataPoint::template_group_id` use a new `TemplateGroupId`;
  `Client::business_profile_node` takes `impl Into<BusinessProfileId>` (new),
  and `BusinessProfileNode::id`, `Profile::id` and `ProfileNodeUpdated::id`
  return it.
- **Breaking — every list takes its cursor the same way** (finding 7 of
  the conventions review): `after`/`before` in the list's query, sent by
  the one-page method and refused by its stream (which manages them; the
  stream's single item is a `ValidationError`), and every stream takes
  its query. New query types, named `List*` (the older `*Query` names
  stay): `ListSignups` (`Signups::list`/`list_stream` took an
  `Option<u32>`), `ListAssignedUsers` (`Waba::assigned_users`/`_stream`
  took a `&BusinessId`), `ListFlows` and `ListFlowAssets` (both
  `#[non_exhaustive]`, built with `new()`; `Flows::list` and `Flow::assets`
  took an `Option<&str>`, `Flows::list_stream` and `Flow::assets_stream`
  took nothing), `ListClientWabas`
  (`MarketingBusiness::client_wabas_with_status` took
  `(&[OnboardingStatus], Option<&str>)`, its stream `&[OnboardingStatus]`).
  `PhoneNumbersQuery`, `WabaListQuery` (both with `after`/`before`
  builders), `TemplateAnalyticsQuery`, `TemplateGroupAnalyticsQuery` and
  `GroupAnalyticsQuery` (now with a `new`) gained the two fields: a struct
  literal of any of the three analytics queries no longer compiles
  without them (use `new` or `..`).
  `Templates::list_stream` refuses a cursor it used to ignore.
  `Waba::subscribed_apps` and `Templates::library` take none: their pages
  document no pagination.
- **Breaking — a stricter OTP namespace** (security review of b805dac,
  8238853; format characters since 7e4801f): `OtpConfig::validate`, and
  so `OtpService::new` (as `Error::Config`), refuses a namespace with
  leading or trailing whitespace, a control character (`Cc`) or a format
  character (`Cf`: U+200B, U+FEFF, bidi controls, …), which printed like
  another tenant's. Migration: a service whose namespace has one no
  longer starts. Fixing the namespace (trimming it, removing the
  character) changes its store keys like any namespace change: codes in
  flight answer `NotFound` once, and cooldowns and issue limits restart.
  Deploy it outside peak login hours.
- **Breaking — the OTP namespace is required** (decided for
  `OPEN_QUESTIONS.md` #34, now closed): `OtpConfig::namespace` is a
  `String` (was `Option<String>`), `OtpConfig::new(namespace)` builds the
  defaults, and `OtpConfig` no longer implements `Default`, so no service
  can share a scope with another by forgetting it; a blank one is still an
  `Error::Config`. Migration: `OtpConfig { namespace: Some(ns),
  ..OtpConfig::default() }` becomes `OtpConfig::new(ns)` and derives the
  same store keys (outstanding codes stay valid); a service that used
  `None` must pick a namespace, and its codes in flight become `NotFound`
  once. The `otp_login` example requires `WA_OTP_NAMESPACE` (a default
  there would have brought the forgotten namespace back).
- `Error::may_have_been_sent` is `false` for a throttling Graph error
  (`ErrorKind::is_rejected_before_processing`) on any status, as the retry
  policy already assumed when it replays a send; the OTP service uses it
  instead of a private copy. The only difference a send could reach is
  gone: a 1xx–3xx answer without a Graph error used to drop the challenge
  and now keeps it (unknown, so the code may be on its way).
- **Breaking for Postgres deployments — message content keeps U+0000**
  (`OPEN_QUESTIONS.md` #18, decided). `InboxSink` and `Inbox::send` record
  the kind, text, payload (strings and object keys) and status error
  exactly as sent, and `PostgresConversationStore` stores them: migration
  3 of `postgres::migrate` converts `wa_messages.kind` and `text` and
  `wa_conversations.last_text` to `BYTEA` (their UTF-8 bytes), and
  `payload` and `error` from `JSONB` to `JSON` (the text as written, which
  keeps a `\u0000` escape), renamed `kind_utf8`, `text_utf8`,
  `last_text_utf8`, `payload_json` and `error_json`. It runs in one
  transaction under an exclusive lock on both tables. Ids, contacts and
  phone number ids stay `TEXT` and still refuse U+0000: Meta never assigns
  one. **Existing rows keep their content byte for byte**: a NUL that
  fd4667e stored as U+FFFD stays U+FFFD, since nothing tells the two
  apart. A content column that is not UTF-8 (only a hand edit makes one)
  reads as `StorageError::Corrupt` naming the column. **Upgrading, in
  this order** (details and a pre-flight query in the
  `wa_adapters::store::postgres` docs, "Upgrading to lossless content"):
  1. **Back up** both tables of every table prefix. The only way back is
     a restore, and it loses what was recorded after the upgrade: webhooks
     the upgraded instances acknowledged are not delivered again, and
     replies sent meanwhile reached the customer but leave the history.
  2. **Stop every instance of the older revision** that writes to these
     tables (webhook receivers, anything calling `Inbox::send`). That
     pauses every webhook consumer they serve, OTP delivery statuses and
     `PARTNER_REMOVED` revocations included; Meta's backoff decides how
     long the backlog takes to drain afterwards.
  3. **Drop the objects of your own on the content columns.** Migration 3
     refuses to run under anything that depends on `payload` or `error`
     (an expression such as `payload->>'type'` would survive the
     conversion and then fail every insert of a payload holding a NUL,
     and its webhook batch with it), naming it and changing nothing;
     Postgres itself refuses views, rules, trigram, `text_pattern_ops`,
     full-text or `lower()` indexes on the others. Triggers and functions
     that name `kind`, `text`, `payload`, `error` or `last_text` are not
     checked by Postgres and would then fail every insert: rewrite them.
     A plain b-tree index on text is rebuilt on the bytes.
  4. **Run `migrate` once, from a one-off job**, per table prefix, with a
     `lock_timeout` and no `statement_timeout` on its connection, and free
     disk for a copy of `wa_messages` and its indexes. Both tables are
     locked for the rewrite (200,006 messages, a 153 MB table: 1 to 2
     seconds on a local Postgres 18), and the lock waits behind any open
     transaction on them while every later query queues behind it.
  5. **Update SQL of your own**: decode the `*_utf8` columns as UTF-8; on
     the `json` columns `=`, `DISTINCT`, `GROUP BY` and `UNION` fail on
     every row, and `->`, `->>`, a cast to `jsonb` or a `jsonb` operator
     fails on a document holding a NUL, failing the whole statement;
     change-data-capture consumers see the new names and types.
  6. **Start the new revision.**

  An older instance left running corrupts nothing, but every inbox
  statement of it that touches content fails on a renamed column: its
  webhooks answer 500 (Meta redelivers them to the upgraded instances),
  its inbox reads fail, a reply it sends reaches the customer but is not
  recorded, and its own `migrate` refuses the upgraded database
  (`VersionMissing(3)`). **Custom stores:** a `ConversationStore` of your
  own now receives U+0000 from `InboxSink` and `Inbox::send`, which no
  longer replace it; one that cannot store it fails the webhook batch
  (Meta redelivers it until it gives up, with every other event in it)
  and logs replies as "message sent but not recorded".
  `conversation_conformance::run` now requires content to round-trip
  exactly, U+0000 included, and `conformance::run` requires `KvStore`
  values to be any bytes and a key holding U+0000 to be refused or kept
  exactly, never stored as another key (the one with U+FFFD in its place,
  or the one without it).

Breaking for anyone pinned to an earlier revision (nothing is released
yet): `ConversationStore::update_status(phone_number_id, id, status, at,
error)`; for a pin from 6034804 on (b805dac included) and before 6909be3,
`AssignedUsersQuery` is now `ListAssignedUsers`; the `validate()` of `TemplateDefinition`, `TemplateEdit`,
`TemplateMessage`, `AuthenticationTemplate`, `AuthenticationUpsert` and
`OtpConfig` returns `Result<(), ValidationError>` like every other public
`validate()`; `OtpConfig` has a `namespace` field; `.xtask` is a workspace
of its own (`cargo xtask …` still works through the alias). Added:
`ValidationError::{CUSTOMER_SERVICE_WINDOW, customer_service_window_closed,
is_customer_service_window_closed}`,
`MarketingBusiness::client_wabas_with_status_stream`, and
`wa_webhooks::SIGNATURE_HEADER` without the `axum` feature.

Consumer skills: the seven broad skills became 24 task-shaped ones
(`wa-rs` routes to the others; `wa-rs-messaging`, `wa-rs-templates-otp` and
`wa-rs-webhooks` are gone, split into `wa-rs-send-messages`,
`wa-rs-interactive-messages`, `wa-rs-media`, `wa-rs-templates`,
`wa-rs-send-templates`, `wa-rs-otp-login`, `wa-rs-webhook-endpoint`,
`wa-rs-webhook-events`, `wa-rs-live-updates`, …). Each ships compiled,
tested example code; `just ci` checks excerpts, frontmatter, links, names
and stamps (`just skills-check`). The developer skills in `.claude/skills/`
are marked `internal`, so `npx skills add vaam-apps/wa-rs` no longer offers
them.

### Security

**A Flow template button's `Debug` printed its `flow_token`, and so did
the service's raw `template` object** (since the library's first Flow
button and the service's first template send, found by M5a's review,
closed by roadmap M5b before any release). The library's
`meta_whatsapp_client::templates::ParameterAction` derived `Debug`, so a
`TemplateMessage` with a Flow button showed the token; the service's
`SendMessage` and `ReplyMessage` (the core's
`meta_whatsapp_server_core::messages` and the axum adapter's request
types) printed their `template` object whole, the Flow's token and every
parameter (a customer's data, a one-time passcode) with it. The action's
`Debug` now shows `[REDACTED]` for the token, as `FlowParameters` does,
and the requests' `template` shows its keys only (`messages::KeysOnly`,
design D121); `Serialize`, what Meta receives, is unchanged. Pinned by
the library's
`a_flow_buttons_token_is_redacted_from_debug`, the core's
`a_templates_flow_token_never_reaches_debug` and the adapter's
`a_templates_flow_token_never_reaches_the_requests_debug`, each failing
if the derive comes back.

**A Flow message's `Debug` printed its `flow_token`** (since the
library's first Flow message, closed by M5a's review before any
release). The library's
`meta_whatsapp_client::messages::FlowParameters` derived `Debug`, so an
`OutboundMessage` carrying a Flow showed the token, the business's
identifier of the Flow session that its data endpoint trusts, to any log
that formatted the message. Its `Debug` now shows `[REDACTED]`, as the
data endpoint's `FlowRequest` does; `Serialize`, what Meta receives, is
unchanged. The service never formatted one (design D103), and its own
request types already showed a parameters object's keys only. A Flow
template button's token (`templates::ParameterAction`) was still shown
until roadmap M5b (above).

**The service's generic template route accepted Meta's zero-tap terms
for a tenant** (since roadmap M1b, closed by M3c's review before any
release). `POST /v1/wabas/{waba_id}/templates` passed a zero-tap
authentication button's `zero_tap_terms_accepted: true` through to
Meta: a tenant could accept Meta's zero-tap terms through the service,
a legal act AGENTS.md § Decisions keeps out of any tenant's request (an
explicit, audited operator action, off by default, or nothing). Such a
definition is now `422 invalid_request` on the key's path
(`components[2].buttons[0].zero_tap_terms_accepted`), wherever in the
definition it is, before any request
(`meta_whatsapp_server_core::templates::ZERO_TAP_TERMS`); no other route
carries it (the authentication route refuses `otp_type: zero_tap`, sends
carry no definition, the template library is not exposed). Zero-tap
stays the owner's (roadmap M3g). The OpenAPI document's schemas are
unchanged.

**A failed OTP send logged Meta's error texts at `debug`** (roadmap M3c,
closed by its review before any release). The service logs Meta's
message, user texts and `details` at `debug` on every route; on `POST
/v1/otp/issue` they can quote the template's parameter, the code. The
OTP route now logs Meta's code and trace id only, at every level
(`ServiceError::from_library_withholding_texts`).

**`FfmpegConverter`: a small JPEG or PNG could take `ffmpeg` to
gigabytes of memory** (roadmap L19b, fixed before any release; measured
against ffmpeg 6.1.1). The JPEG path passed a photo's EXIF through for
its orientation, and ffmpeg's EXIF reader copies a value once for every
IFD entry pointing at it, over every `APP1` segment it meets: a 67 KB
JPEG of one crafted segment took 916 MB, a 264 KB one of four 3.6 GB,
a 658 KB one of ten 8.4 GB in 53 s, all far inside the 64 MiB input
bound and each allocation under `-max_alloc`. A PNG's colour profile
(`iCCP`) was passed through too, and ffmpeg inflates it whole: one
200 KB chunk inflating to 200 MiB took 660 MB. The converter now walks
a JPEG's segments before ffmpeg starts and passes on only those ffmpeg
reads whole: the tables, the frame header, the scans and their data,
the first JFIF and Adobe segments rewritten to their fixed fields, the
first colour profile segment (`APP2`, `ICC_PROFILE`) when it holds a
whole profile of at most 16 KiB in one chunk, and, in place of the
first EXIF segment, a minimal EXIF of 36 bytes carrying its Orientation
alone (1 to 8; none without a valid one), which ffmpeg still applies.
Every other `APP1` (EXIF, XMP), every other `APP2` (so a profile split
over several chunks is dropped whole, and that image loses its colour
profile), `APP13`, comments, the other application segments, markers
ffmpeg does not decode, and anything after the end of image are
dropped; a JPEG cut short, with a segment running past the end, or with
a table, frame or scan header whose length is not its content, is
`ConversionError::InputRejected` (a truncated JPEG was decoded partly
before). A PNG keeps its first `iCCP` chunk only if it is at most
16 KiB, and no other: a JPEG and a PNG both keep one profile of at
most 16 KiB. Through the converter, the crafted EXIF JPEG now
peaks at about 50 MB and the profile PNG at about 48 MB
(`ffmpeg_applies_the_orientation_of_a_jpeg_whose_exif_is_a_bomb`,
`ffmpeg_keeps_a_small_colour_profile_and_drops_a_large_one`, each with
the unstripped file as its control;
`ffmpeg_keeps_a_jpeg_s_small_colour_profile_in_one_chunk` shows a
JPEG's profile still reaching a JPEG and a PNG result).

`pulldown-cmark` (the bot's Markdown parser) is locked at 0.13.6 for
RUSTSEC-2026-0414, exponential event growth from wikilinks with empty
display text, and RUSTSEC-2026-0433 (published 2026-11-02), quadratic
parsing of nested image wikilinks (0.13.5 had fixed the first only). The
bot never enables `ENABLE_WIKILINKS` (its options are tables and
strikethrough), so it was not exposed to either; `cargo deny` refuses
the advisories all the same.

Found and fixed during review, before any release: an OTP account takeover
through Meta's country-code prefixing (OTPs now require E.164 with `+`); an
inbox reply to a `wa_id` reaching the wrong person for the same reason;
id path injection into Graph URLs (segment-safe path builder); webhook dedup
markers that could swallow a retried event for 7 days (now a lease);
forged signatures accepted with a blank app secret; `client_secret` leaks via
reqwest error URLs, redirect `Referer` headers and `Debug` output; an
unverified `business_id` stored from the browser; a Postgres CAS that could
resurrect a used OTP challenge; a devcontainer firewall that failed open.
The first firewall fix covered only one trigger (an ad-blocking resolver's
sinkholed answers); any other error before the last lines, such as a
rate-limited `api.github.com/meta`, still left egress wide open. The script
now installs the default-deny policies first and fails closed on any error,
with a dated snapshot of GitHub's ranges for when the live list is
unavailable.

The example servers, which integrators copy, were open: both listened on
every interface, `cms_inbox` served any merchant's conversations and
replies to anyone, `embedded_signup` took the tenant from the query string
(one merchant could resume another's onboarding with their own PIN), and
one shared PIN registered every merchant's number. They now require a
tenant bearer token, check that the tenant owns the phone number before
reading the token vault, take the PIN from the merchant per attempt, and
bind to `127.0.0.1` unless told otherwise. The Flows endpoint's handler
example now verifies `X-Hub-Signature-256` before decrypting, and the
Redis store's docs require `noeviction` (a `volatile-*` policy silently
evicts OTP issue logs and dedup markers).

The final security review of 8ee6fab found, and fixed before 7940d15:

- **H1 — an OTP code was valid across merchants.** Store keys were
  HMAC(pepper, number | purpose), so `OtpService`s sharing a store and a
  pepper (several merchants of one integrator) shared records: a code
  merchant A sent verified at merchant B for the same number and purpose,
  an issue at A replaced B's code, and cooldowns and issue limits were
  pooled. Codes are now bound to the sending `phone_number_id` and to
  `OtpConfig::namespace` (a new field, optional at first and required
  since d67b3ac; a blank one is a config error). Upgrading changes every key once: outstanding codes answer
  `NotFound` and issue logs restart.
- **M1 — one NUL in a customer's message blocked the whole webhook batch on
  Postgres.** Postgres cannot store U+0000, so `InboxSink` failed every
  delivery of that batch until Meta dropped it after 7 days, with every
  other event in it. `InboxSink` and `Inbox::send` stored U+0000 in
  message content as U+FFFD (lossy, and provisional: the choice was
  reserved for the maintainer, `OPEN_QUESTIONS.md` #18). Superseded: the
  owner decided #18, and message content now keeps U+0000 (Changed).
- **L1 — a status or revoke on one number could change another number's
  message.** `ConversationStore::update_status` matched the message id
  alone; it now takes the business `phone_number_id` first and both stores
  match on it (breaking for custom stores).
- **L3 — the body was read before the signature was looked at.** The axum
  route buffered an unsigned request up to the body limit (and answered
  `413` rather than `401` when it was larger). A missing or malformed
  `X-Hub-Signature-256` is now refused with `401` before the body is read.
- **Credential allowlist narrowed.** Tokens went to any `*.fbsbx.com`,
  `*.facebook.com` or `*.whatsapp.net` host on any port, and to
  `graph.facebook.com` even when the client was configured for a proxy.
  Now only the configured Graph endpoint's origin and
  `https://lookaside.fbsbx.com` on the default port (media downloads)
  receive one; the host is compared exactly, so subdomains, suffix and
  trailing-dot tricks and IDN look-alikes are refused before sending.
- **OTP codes go through `Messages::send`.** `OtpService` posted its own
  body, so `OutboundMessage::validate` never ran on it and it kept a
  private copy of the response decoding.
- The security review of b805dac found (all Low or informational), and
  fixed:
  - **A revoke could delete a message of the other direction.** Revokes
    were applied by message id and business number; the customer's could
    delete the business's message and an echoed one the customer's.
    `ConversationStore::revoke` also matches the direction. It does not
    match the conversation (asked for too), which the owner decided to
    keep on 2026-09-25 (#37, closed above).
  - **A revoke that arrived before its message was dropped**, and the
    message, when it came (a later history chunk, a redelivery), was
    stored with the content its sender had deleted. The revoke now leaves
    a tombstone under the message's id (`StoredMessage::tombstone`, kind
    `StoredMessage::REVOKED`), which keeps the content out. The final
    review of 0f81e98 found the same leak one step later: a media
    placeholder revoked before its content arrived was still filled with
    it. `fill_media_placeholder` now refuses a revoked row (af5b1f8).
  - **History was stored one round trip per message** while the webhook
    request waited: a large sync could outlast the 60-second dedup lease,
    and Meta's retry then ran a second pass concurrently. Each chunk is
    now one `append_synced` batch (one Postgres statement), and media
    contents find their contact in an index instead of a scan per item.
  - **A device clock in the future pinned a conversation to the top.**
    Synced device timestamps are bounded by `InboxSink`'s clock plus 5
    minutes (the payload keeps Meta's value).
  - **A storage error named a message id** (Meta's ids encode the
    customer's phone number) in text the webhook handler logs. The
    Postgres adapter's status errors no longer carry it.
  - **L6 — an OTP record copied to another key verified there.** The code
    hash covered the challenge id and the code, not the store key, so
    whoever could write the store (a shared Redis) without the pepper
    could ask for a code for their own number, copy their record over the
    victim's key (another number, purpose or namespace) and verify as the
    victim. The code hash now covers the store key. Upgrading: codes in
    flight answer `Invalid` once (10-minute TTL by default).
  - `OtpConfig::validate` refuses a namespace with edge whitespace or
    control characters (two tenants that print alike), and since 7e4801f
    format characters too; breaking, see "Changed" for the upgrade. The
    rustdoc and guides say the namespace and the purpose are server-side
    constants, never request input.
  - `Error::may_have_been_sent` said "`true` for any non-4xx status" but
    answered `false` for a Graph error on a 1xx–3xx response; it now
    answers `true` there too (unknown), so the OTP service keeps the
    challenge. A Graph error built without a status stays `false`.
- **Send decode errors no longer quote the recipient.** An unreadable
  response of `Messages::send` or `Marketing::send` (which echo the
  recipient's number) is reported without the body snippet and without
  serde's message.
- **A paged answer that fails to decode no longer shows its paging
  links.** Meta's `paging.next` and `paging.previous` URLs can carry the
  request's `access_token`, and `Error::Decode` kept the first 512 bytes
  of the body (and serde's message, which quotes values), which its
  `Debug` prints. Roadmap L17's review (PR #48) found it and fixed the
  catalog reads and every stream; every other one-page read of a list
  still leaked: templates (`list`, `library`, a template group's first
  page), a WABA's phone numbers, subscribed apps and assigned users, a
  business's WABAs, analytics, groups and join requests, flows and flow
  assets, signups, blocked users, QR codes, client WABAs, credit lines
  and verification submissions. The rule is now structural, in
  `meta-whatsapp-client`'s shared decoder behind `GraphRequest::send`:
  a body that fails to decode and names a `paging` key or `access_token`
  gives an `Error::Decode` with a placeholder snippet and only serde's
  error category, line and column. It reads the body, not the target
  type, so it covers a page nested in an object and a module's own paged
  struct; any other answer keeps its snippet. The review of that change
  found, and fixed before it merged:
  - **The token stayed in every page that decoded.**
    `meta_whatsapp_core::paging::Paging` kept Meta's `next` and
    `previous` links as sent, and its `Debug` and `Serialize` printed
    them. Deserializing now removes their `access_token` and
    `appsecret_proof` query parameters (the rest of the link, `after`
    and `limit` among it, stays). Nothing followed the links: streams
    re-issue the request with `after`.
  - **`HttpResponse`'s `Debug` printed the whole body**, and
    `StreamingResponse`'s the header values. Both now print the status
    and the header names, and `HttpResponse` the body's length.
  - **An `Error::Http` built from a 2xx body kept its snippet** (a
    `"success": false` answer of `send_success`, `send_checked`, and five
    modules) and so did one from a non-2xx body that is not a Graph
    error. They take the same rule as `Decode`, through one helper.
  - **A stream item that did not decode kept serde's message**, which
    quotes the item; it is withheld as the page is. `Flow::preview`'s
    answer is withheld too: its link's `token` lets anyone view the
    Flow.
  - **A preview that decoded still showed its token, and an asset its
    signature.** A follow-up of that review: `FlowPreview`'s derived
    `Debug` printed `preview_url` whole, `token` included, so logging a
    `FlowPreview` (or a `FlowDetails` that asked for `preview`) shared
    the Flow with whoever read the log, for up to 30 days; `FlowAsset`'s
    printed `download_url`, a signed CDN link that needs no token, whole,
    giving away the Flow JSON. Both are now a `SecretUrl` (breaking, see
    Changed), whose `Debug` is built from the parsed link: scheme, host,
    port and path, each query parameter's name with `<redacted>` as its
    value (`…/preview/?token=<redacted>`), user info as `<redacted>@`,
    a fragment as `#<redacted>`, and a link that does not parse as an
    absolute URL as `SecretUrl(<redacted: not a URL>)`, never as itself.
    `expose_secret()` returns the whole link, and `Serialize` still
    writes it whole. A page of assets that does not decode is now
    withheld even without `paging` in its body (`Flow::assets`; only a
    body naming `paging` or `access_token` was before), as the preview's
    answer and the assets stream's pages are. Tests:
    `preview_debug_never_shows_the_viewing_token`,
    `asset_debug_never_shows_the_download_signature`,
    `an_assets_page_that_does_not_decode_keeps_its_links_out_of_the_error`
    and `common::secret_url`'s tests (encoded names, `;` inside a value,
    user info, unparseable links).
  - A test scans the client crate's sources (outside comments, string
    literals and test code) so that no module builds an error from a
    body itself: a decode error with a body that is not a constant (an
    alias of `Error` included), a `body_snippet` not from the shared
    helper, a call of `snippet`, or a serde parse of a body outside the
    shared decoder. Its few exceptions are pinned to their function.
- The security review of `meta-whatsapp-server-core` (on the branch that
  extracted it) found, and fixed before it merged:
  - **H1 — a capability one `Authorizer` made was accepted by another.**
    `Authorizer::new` is public, so any crate could build one over records
    of its own, have it make an `AdminCaller` or a `Caller` for any
    tenant, and hand it to the service's `Authorizer`, which then read,
    stored, rotated and deleted vault tokens. Each `Authorizer` now has an
    identity of its own that `Caller`, `AdminCaller`, `OwnedNumber` and
    `OwnedWaba` carry, and every core method taking one refuses another's
    with `403 forbidden`, logged at `warn`, before it reads or writes
    anything. `Authorizer::store_token` and `rotate_vault` now fail with a
    `ServiceError` (the same code as before for the vault's own failures).
    A second review found the server re-opening it: its handlers were
    public, took a `Caller` or an `AdminCaller` by value and acted on the
    records for `Caller::tenant()` without asking the `Authorizer`. A
    crate holding an `AppState` handed `api::numbers::list_wabas` a
    forged `Caller` (any tenant's WABAs) and `api::admin::mint_platform_key`
    a forged `AdminCaller` (a real platform key for every tenant), and
    that key read a tenant's vault token through the service's own guard
    and extractor. The handlers, and `idempotency::run` (it takes a tenant
    as given), are crate-private now; `Authorizer::admit` and
    `admit_admin` ask the core's check of a capability an adapter took
    from outside its own code, and the server's `Caller` and `AdminCaller`
    extractors call them on what they find in a request's extensions
    (`403 forbidden` otherwise). So the brand holds for the core's
    methods, the server's extractors and every handler, which only the
    routers reach, behind their guards.
  - **L4 — the tokenless Graph client was only tokenless by convention.**
    `Authorizer::new` refuses a client built with a token (a
    configuration error) rather than stripping it: the library's `Client`
    cannot drop one, and a silent strip would hide the misconfiguration.
    So `Authorizer::new`, and `meta_whatsapp_server::state::AppState::new`,
    `with_settings` and `from_backend`, return a `Result`.
  - **M1 — `AppState::store` was public**, a way around the handlers to
    the records that decide who owns what; it is crate-private. The
    handlers were a way around too, public themselves and writing the
    records for whatever capability they were handed (see H1): they are
    crate-private now, so another crate reaches the records only through
    the routers.
  - **L3 — `Debug` printed kept answers.** `Repeat::Replay`,
    `IdempotencyState::Completed`, `IdempotencyRecord`,
    `idempotency::Outcome::Answered`, the server's `MemoryStore` and its
    `idempotency::Success` print a body's length (`body_len`), never its
    bytes (`MemoryStore` prints counts only: no idempotency key either).
  - **L1 — the visibility pins could pass for the wrong reason.** The
    `compile_fail` doctests on `Tokens` accepted any compile error (a
    typo'd path passed). They are `trybuild` UI tests now
    (`tests/visibility.rs` in both service crates), each checked against
    the compiler's error code and text, with a control case that names
    every path they use and compiles; `AppState::store` and
    `AppState::authz` are pinned too, and so are the handlers
    (`api::admin::mint_platform_key`, `api::numbers::list_wabas`) and
    `idempotency::run`.
  - An admin unbind logged "unbinding a WABA without a usable token"
    before its admin was checked, so a refused one logged an unbinding it
    did not do. The line now follows the unbind.
  - **L2**, a race in `OwnedWaba::forget`, fixed later with roadmap S2
    (it was left open when this review's fixes merged). It deleted the
    WABA's token and binding whatever they became since the WABA was
    opened: attached again in between (a new token, another tenant), the
    new ones went. The same race in `OwnedNumber::failed` and
    `OwnedWaba::failed`: a `190` answered to a capability made before
    the WABA was attached again marked the new binding's numbers
    `reconnect_required`. A capability now keeps the binding it was made
    from (its tenant and `attached_at`, a `BindingEpoch`) and, for an
    `OwnedWaba`, the version of its vault record: `forget` deletes that
    token and that binding only, each checked atomically by its store,
    and `failed` marks that binding's numbers only. And a capability is
    made only from a token read while its binding held: S2's review
    found the binding and the token read apart, so a WABA moved to
    another tenant between the two reads gave the old holder a
    capability with the new holder's token (which it called Meta with,
    and `forget` deleted); the binding is now read again after the
    vault. Not covered: a binding refreshed for its own tenant without
    an unbind (a reconnect, a token rotation) keeps its epoch, so a
    `190` answered after the refresh to a capability made before it
    marks its numbers again, until the next attach (roadmap S2b: a bind
    generation).
- The security review of roadmap S2 (the port contracts) found, and its
  remediation did:
  - **M1 — a capability's token was not tied to the binding it
    recorded.** A WABA moved to another tenant between a capability's
    read of the binding and its read of the vault gave the old holder a
    capability with the new holder's token, which unsubscribed the new
    holder's app, and whose `forget` deleted the new holder's token (a
    tenant's deletion, making capabilities from a listing seconds old,
    widened the window). The binding is read again after the vault,
    before anything the vault answered is used: moved, no capability,
    `503` (retryable), a missing token included, which the admin unbind
    used to take for the old holder's and answer by deleting the new
    holder's binding. A tenant's deletion skips a WABA that moved since
    its listing. The rule that makes the re-read sound is written into
    the `RecordStore` and `TokenVault` docs: the vault is written for a
    WABA only by its current holder, an attach binds, stores, then
    confirms, every unbind deletes the token before the binding.
    `forget` keeps deleting the token before the binding (the review's
    suggested reverse order would leave, when the token moved meanwhile,
    a token no binding holds). Found in the remediation, and closed after its
    review: an attach whose binding was removed, and the WABA bound to
    another tenant, between its own binding and its store, stored its
    token under the other tenant's binding (two operator actions within
    one request), and subscribed the app with it. The attach now binds,
    stores, then confirms (`Authorizer::store_token`, `503` and its own
    write taken back when the binding moved). What remains, narrower:
    another tenant's attach landing whole between an attach's read of
    its binding and its store loses its token to that take-back (its
    binding is left with no token until it attaches again), and a
    capability of its own made in between carries the first attach's
    token; closing it needs the vault record to name its binding, a
    change of the stored format (the owner's).
  - **M2 — undated events of a WABA's previous holder reach its new
    holder** (it predates S2): errors, history chunks (message text) and
    undated group updates that Meta redelivers, for up to 7 days after a
    failed delivery, after the WABA moved to another tenant. Contact
    syncs were dated all along (`state_sync[].metadata.timestamp`, "when
    the webhook was triggered") and now are. The rest is roadmap S2b: a
    setting `undated_after_move`, operator-only within 7 days and an
    hour of a move by default (design D36). The docs that said a move
    never brings the previous holder's events now say which do.
  - **L1 — a stale capability's unsubscribe was not conditioned.**
    `OwnedWaba::still_bound` is asked before every `unsubscribe_app` a
    capability makes; the Graph call's own window remains, and `forget`
    then logs at `warn` (the WABA's id, no token) that the new holder's
    subscription may be gone.
  - **L2 — a conditional vault delete unlinked a new record's numbers**
    (see `TokenVault::delete_if_unchanged` above).
  - **L3 — an event of the second its binding began went to the new
    holder**: it goes to nobody now (see "Changed"); a skew margin after
    a move is S2b's.
  - **L4 — the route guard cannot be checked on a third-party
    backend** until the conformance suites move into the core: roadmap
    S3 includes the `RouteGuard` cases (since landed: "The service
    core's conformance suites", under "Added").
- **Credential allow list widened, for one URL (roadmap L10a).** Meta
  serves the Parent BSUID Accounts API from `api.facebook.com`, without
  an API version, not from Graph (`business-scoped-user-ids`; the page's
  changelog entry of May 28, 2026 corrected the host from
  `graph.facebook.com`). A token now reaches that host for
  `GET https://api.facebook.com/{digits}/parent-bsuid-accounts` only:
  https on the default port, the host compared exactly after URL
  parsing, the path exactly two segments (ASCII digits, then the edge,
  compared as sent: percent-encoding kept, `.` and `..` resolved), and
  no query, fragment or user info. Any other path (a version segment, a
  trailing segment or slash, another edge, an id that is not digits, a
  percent-encoded `/`), any other method, `http` or another port on
  that host is refused with `Error::Validation` on `url` before the
  transport, and the error names the host and method, never the path,
  the query or the token. The allow list is data now (`CREDENTIAL_RULES`
  in the client's request module: the media host's line unchanged, this
  one added), so the next exception is one reviewed line; neither line
  follows a configured Graph proxy (`ClientBuilder::endpoint`): behind
  one, the token goes to the proxy, the media host and this URL, never
  to `graph.facebook.com`. A redirect cannot carry the token past that
  path: see the next entry.
- **Credentials no longer follow a redirect that keeps them**
  (`meta-whatsapp-adapters`, the `HttpTransport` port; found reviewing
  L10a). reqwest (0.13, with tower-http's redirect service) rebuilds every
  hop from the request's original headers and drops `Authorization`,
  `Proxy-Authorization` and `Cookie` only on a hop that changes scheme,
  host or port from the URL that answered it. So the stock
  `ReqwestTransport` sent the token on a same-origin redirect: from the
  one Parent BSUID Accounts URL to any other path on `api.facebook.com`,
  past the rule above. Worse, and older than L10a: after a redirect from
  any origin the client allows (Graph, the media host, a configured
  proxy) to another origin, a second redirect within that other origin
  carried the token there. A request that carries one of those headers
  now goes through a second `reqwest::Client`, with the same settings,
  whose redirect policy stops at any hop that keeps scheme, host and
  port: that 3xx is the response (`Error::Http` in the client). Hops to
  another origin are followed without the credentials, up to 10, as
  before; requests without credentials are unchanged. A client given to
  `ReqwestTransport::with_client` keeps its own policy (its rustdoc says
  to build it with `credential_redirect_policy()` or with no redirects;
  `with_clients` takes a plain and a credentialed client, see Added). The
  `HttpTransport` rustdoc states the rule
  for other adapters: follow no redirect for a request that carries a
  credential, or drop it on every hop. Tests:
  `a_redirect_within_the_origin_never_carries_credentials`,
  `a_second_redirect_within_another_origin_never_carries_the_token` and
  `credentialed_redirects_between_origins_are_bounded`
  (`meta-whatsapp-adapters/tests/reqwest_transport.rs`); the first two
  fail on the previous transport.
- **`GraphRequest::header` cannot attach a credential** (older than
  L10a; found reviewing it). With `no_auth()`, or on a client without a
  token, `.header("authorization", …)` sent a token to any URL, plain
  `http` included, unchecked by the credential rules. `header()` now
  refuses `Authorization`, `Proxy-Authorization` and `Cookie`, whatever
  the name's case, with `Error::Validation` on the name before any
  request (the value is never shown); `bearer()` and `oauth()`, which the
  rules check, are the only ways to attach a token. The name is parsed
  (`HeaderName::from_bytes`) instead of `from_static`, which panicked on
  an uppercase or invalid name: any case is accepted and sent lowercase,
  and an invalid name is a validation error. Tests:
  `header_never_carries_a_credential`, `header_names_are_parsed`.
- **User info in a URL is a credential too** (older than L10a; found
  reviewing the fix above). reqwest takes a URL's user name and password
  out of it and sends them as `Authorization: Basic`, a header the
  transport never saw: the stock `ReqwestTransport` chose its client from
  the request's own headers, so such a request went through the plain
  client and, after a hop to another origin, reqwest put the header back
  on every hop within it (a local test recorded the `Basic` value there).
  The transport now chooses from the request reqwest built, so user info
  takes the credentialed client like a header. And the client refuses
  such a URL before sending (`Error::Validation` on `url`, the user info
  never shown), with or without a token or `no_auth()`: with `no_auth()`
  it was another way to send a credential to any host, which no rule
  checked. `HttpRequest`'s `Debug` no longer prints user info. Tests:
  `a_url_with_user_info_never_follows_a_redirect_with_it` and
  `with_clients_never_sends_a_credential_to_a_second_hop`
  (`meta-whatsapp-adapters/tests/reqwest_transport.rs`),
  `a_url_with_user_info_is_refused` (`meta-whatsapp-client`),
  `debug_never_prints_user_info` (`meta-whatsapp-core`); each fails on
  the previous code. What the origin check sees is pinned by
  `the_credential_redirect_policy_compares_origins_as_parsed` (the default
  port spelled out, IPv6 literals, IDNs), and by
  `a_redirect_to_the_same_origin_spelled_another_way_is_not_followed` and
  `a_redirect_that_turns_a_post_into_a_get_keeps_the_rule`.
- **A streamed request's error body is read to 64 KiB, not whole**
  (`meta-whatsapp-client`; found by the security review of PR #60).
  `GraphRequest::send_streaming`, the media download's request, buffered a
  non-2xx body to its end before decoding it, so a hostile or broken
  answer (a media URL, a cross-origin redirect target) could make the
  client buffer any size, past the caller's `max_bytes` and the 16 MiB a
  whole file may take, while the service held a download slot. It now
  reads at most 64 KiB, pulls no chunk past them and drops the stream
  (closing the connection rather than draining it). Graph's error
  envelope is a few hundred bytes, so it still decodes to the same
  `Error::Api` with its `http_status`; what does not decode (an envelope
  cut at the cap, a proxy's error page) is an `Error::Http` with its first
  512 bytes, withheld as before when they may carry the token. A 2xx
  stream is unchanged. The bound is on what the transport streams: a
  transport that keeps the port's default `send_streaming` has buffered
  the whole body through `send` before the client sees a chunk. Buffered
  requests (`send`) still get the whole body from the transport, which the
  stock `ReqwestTransport` reads without a limit: their answers come from
  the configured Graph endpoint, from `api.facebook.com` (the Parent BSUID
  Accounts call) and from the targets of the cross-origin redirects it
  follows (production guide §4; a follow-up). Tests:
  `request::streamed_error_tests` (an endless body is read for four 16 KiB
  chunks and no fifth; an envelope of exactly 64 KiB decodes and one byte
  more does not; a 2xx body of 128 KiB is read whole).
- **`MediaInfo`'s `Debug` no longer prints the signed media URL**
  (`meta-whatsapp-client`; found by the security review of PR #60).
  `media::MediaInfo` derived `Debug`, so its `url`, a
  `lookaside.fbsbx.com` link signed in its query, reached any log line
  that printed a `MediaInfo`, `MediaDownload`, `VerifiedDownload` or
  `DownloadedMedia`. The link opens nothing without the access token and
  expires after five minutes, so it stays a `String` (no type change),
  but logs outlive it: `Debug` is now written by hand and shows the URL as
  `SecretUrl` shows a link (scheme, host and path, `<redacted>` for every
  query value; `<redacted: not a URL>` for one that does not parse).
  Every other field prints as before. Test:
  `media_info_debug_hides_the_url_signature_the_download_uses_it_whole`.
  `DownloadedMedia`'s `Debug`, derived until then, printed the whole file
  as a byte string (a customer's photo or document, in any log line that
  printed the result of `download_bytes`): it now shows `info` and
  `data_len`. Test: `downloaded_media_debug_shows_the_length_not_the_file`
  (found by the sabotage review of this change).
- **A webhook's signed media and CDN links no longer reach `Debug`**
  (`meta-whatsapp-webhooks`; found by the security review of PR #62).
  `fields::MediaContent` (the `image`, `audio`, `video`, `document` and
  `sticker` of an inbound message, an echo, a history message or an
  edit, and a call's recording and transcript) derived `Debug`, so its
  `url`, a `lookaside.fbsbx.com` link signed in its query, reached any
  log line that printed a payload, a `WebhookEvent` or a message; so did
  `fields::Referral`'s `image_url`, `video_url` and `thumbnail_url`,
  Meta CDN links (`scontent.xx.fbcdn.net`) signed the same way. Both
  `Debug`s are now written by hand and show those links as
  `MediaInfo`'s does: scheme, host and path, `<redacted>` for every
  query value, `<redacted: not a URL>` for one that does not parse.
  Every other field prints as before; the fields stay `Option<String>`
  and serialize whole, so event data (and the service's snapshots) is
  unchanged. The redaction moved to `meta-whatsapp-core`, as
  `secret::RedactedUrl` (a `Debug` wrapper) and `secret::redacted_url`,
  so the webhooks crate uses it without depending on the client;
  `meta-whatsapp-client`'s `MediaInfo` and `SecretUrl` print exactly as
  before. Tests: `redacted_debug.rs` in `meta-whatsapp-webhooks` (every
  fixture re-read with a sentinel signature on each signed link: absent
  from `{:?}` and `{:#?}` of the payload and its events, present in
  their JSON), and `secret::tests` in `meta-whatsapp-core`.
- **`ReqwestTransport` bounds the body it buffers: 256 MiB by default**
  (`meta-whatsapp-adapters`; the follow-up the security reviews of PRs
  #60 and #62 recorded). `send` read a 2xx or error body with
  `response.bytes()`, without a bound, from the Graph endpoint or proxy,
  `api.facebook.com`, a caller's `request_url` and any cross-origin
  redirect target. It now reads at most
  `ReqwestTransportBuilder::max_response_bytes` (default
  `http::DEFAULT_MAX_RESPONSE_BYTES`, 256 MiB; `None` for no bound;
  `ReqwestTransport::with_max_response_bytes` for a transport from
  `with_clients`, which gets the same default): a `Content-Length` past
  it is refused before the body is read, and the body is read chunk by
  chunk and refused as soon as it passes it, a chunked or
  close-delimited one included. The error is a `TransportError::Backend`
  saying `response body exceeds <n> bytes` (not retried; reported as
  possibly sent, since an answer came back), never the body or the URL,
  and the connection is dropped, not drained. 256 MiB rather than less
  because analytics field expansions (`Analytics::pricing`,
  `conversation`, `calls`) are unpaged: a year of `HALF_HOUR` points by
  several dimensions can run to a hundred MiB (their rustdoc says to
  split such a range or raise the bound). `send_streaming` is unchanged
  (the client bounds media downloads and their error bodies); the port's
  default `send_streaming` buffers through `send` and so inherits the
  bound (core rustdoc). Tests in `tests/reqwest_transport.rs`, against a
  raw HTTP/1.1 server: a body of exactly the bound is read whole, one
  byte more is refused, for 2xx and errors and with a `Content-Length`,
  chunked or close-delimited; a declared length past the bound is refused
  with no body sent; 32 MiB past the bound without a length make the
  server's writes fail (not drained); `None` reads 4 MiB and refuses no
  declared length; the default, from the builder and `with_clients`;
  `send_streaming` unbounded. `connection_refused_is_connect_and_never_shows_the_url`
  now keeps its port bound (not listening) instead of binding, dropping
  and connecting, which raced a parallel test's listener.
- **A group invite link no longer reaches `Debug`**
  (`meta-whatsapp-webhooks`). `fields::GroupUpdate` derived `Debug`, so
  `invite_link` (`https://chat.whatsapp.com/<code>`, whose code lets
  whoever holds it join or ask to join the group) reached any log line
  that printed a group webhook or its event. Its `Debug` is now written by
  hand and shows the link through the new
  `meta_whatsapp_core::secret::RedactedPath`, which keeps scheme, host and
  port and hides the path, query, fragment and user info
  (`https://chat.whatsapp.com/<redacted>`); `RedactedUrl` would not
  have hidden it, since it shows the path. The field stays
  `Option<String>` and serializes whole (the service's event snapshots are
  unchanged). Tests: `no_group_invite_code_reaches_debug_of_a_payload_or_its_events`
  (every fixture with an `invite_link`, a sentinel code planted) and
  `secret::tests::redacted_path_keeps_only_scheme_host_and_port`.
- **The client's group invite link answer no longer reaches `Debug` or a
  decode error** (`meta-whatsapp-client`; found by the security review of
  this change). `groups::InviteLink`, the answer of `Group::invite_link`
  and `Group::reset_invite_link`, derived `Debug`, so the code the
  webhook's `GroupUpdate` now hid was printed whole by the call that
  fetches it. Its `Debug` is now written by hand, through
  `RedactedPath` (`https://chat.whatsapp.com/<redacted>`); the field stays
  a `String`. An answer that does not decode is an `Error::Decode`
  without the body or serde's message (`send_withheld`), where it used to
  carry the body's first bytes, link included. Test:
  `invite_link_code_never_reaches_debug_or_a_decode_error`.
- **`ReqwestTransport`'s bound no longer refuses an answer without a
  body** (found by the same review). A `HEAD`'s answer and a 304 may
  carry the `Content-Length` of the body a `GET` would get; the up-front
  refusal now skips them (and a 204), the read loop still bounds what
  arrives. New tests: `an_answer_without_a_body_is_not_refused_for_its_declared_length`,
  `a_redirect_target_is_bounded_like_the_url_asked_for` (a bodiless
  302 to another origin whose body is past the bound: refused) and
  `the_bound_holds_over_http2` (h2c with prior knowledge: a body at the
  bound is read, one past it is refused with and without a
  `content-length`, an 8 MiB answer too, and the transport serves the
  next request after them).
