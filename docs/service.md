# How the service is built

Part of [meta-whatsapp-rs architecture](architecture.md).

## Service (`meta-whatsapp-server`)

Apps not written in Rust use meta-whatsapp-rs through a service, deployed
as a container and called over HTTP. Its design, with the owner's
decisions and the delivery milestones, is
[docs/design/server.md](design/server.md); what is built so far is in
[docs/coverage.md](coverage.md). The rules that bind it to the library:

- **A family of crates on the facade.** The service's crates depend on
  `meta-whatsapp-rs` and on each other, never on another crate of the
  library, and no library crate depends on them. Each is `publish =
  false`, a workspace member (so `just ci` covers it) but not a default
  one. What the service cannot build from the facade, an integrator could
  not either: the gap is a library change of its own, not a private
  shortcut.
  - `crates/meta-whatsapp-server-core`: the framework-free core. The
    domain (tenants, keys, bindings, idempotency records), the
    authorization order (credential to `Caller`; ownership to
    `OwnedNumber`/`OwnedWaba`, the only way to a vault token; each
    capability works only with the `Authorizer` that made it, which
    refuses another's with `403`; an adapter that takes a capability
    from outside its own code calls `Authorizer::admit` or
    `admit_admin` before acting on it, as the service's extractors do:
    design §8.1), event
    routing and polling, the idempotency engine (a key's fingerprint
    the operation and its canonical input, since S6), the rate limiter
    (a request charged by its operation's class, since S6), the error
    model as data (`ServiceError`: an `ErrorCode`, one constant per row
    of `CODES`, generated from one table since S6, its status as a
    number, `retryable`, `may_have_been_sent`), and the operations
    as services an API adapter parses for, calls and renders: since
    roadmap S5a the admin ones (`admin::Admin`, opened with an
    `AdminCaller` its `Authorizer` admits), since S5b the messages
    (`messages::Messages` on an `OwnedNumber` its `Authorizer` made and
    admits, over the send request
    `messages::SendMessage`, which names no API toolkit's type: an
    adapter converts its own request into it) and running an operation
    under an idempotency key (`idempotency::run`, for a `Caller` its
    `Authorizer` admits: a status, a body, and whether it replayed),
    since S5c the numbers (`numbers::Numbers` on an admitted
    `OwnedNumber`: details, the business profile read and changed;
    `numbers::Waba` on an `OwnedWaba` its `Authorizer` admits,
    `admit_waba`: disconnecting) and the templates
    (`templates::Templates` on an admitted `OwnedWaba` of the admitted
    `Caller`'s own tenant, over the adapter's `templates::TemplateCache`:
    the list, the lookup of an id in its WABA, create, delete), and
    since S5d the media (`media::Media` on an admitted `OwnedNumber`,
    with the adapter's transfer slots: an `Upload` checked before any
    request, a download verified against Meta's SHA-256, whole or as
    `media::MediaStream`, a `futures::Stream` of the library's `Bytes`
    held one chunk behind, which ends with a `StreamStopped` instead of
    its last chunk on a mismatch, and a deletion of the number's own
    media only), and since S5e the webhook pipeline (`inbound::Pipeline`,
    built on a `Backend` alone: a delivery's signature checked against
    every app secret before any store is touched, then the library's
    `WebhookHandler`, each event under its dedup lease, routed by the
    records, never by the payload, into the inbox and the outbox; the
    answer, `Delivered` or a `Refused` with its status, only once every
    event is recorded), and since S6 the tenant operations by id
    (`operation::Operation`: the HTTP adapter's `operationId`s), which a
    request's rate class and its idempotency fingerprint follow whatever
    the adapter, with the `Authorizer`'s writes to the vault reached
    only through `admin::Admin`. It depends on the
    facade without its adapters' features: no axum, no sqlx, no utoipa
    (the `http` crate is in its graph only through the library, whose
    `HttpTransport` port and client speak it; no `http` type crosses the
    core's API).
  - The backends (roadmap S7), each on the core and the facade alone:
    `crates/meta-whatsapp-server-store-memory` (`MemoryBackend`,
    development and tests) and `crates/meta-whatsapp-server-store-postgres`
    (`PgBackend` through sqlx, the facade's
    `meta_whatsapp_rs::adapters::store::postgres::sqlx`, with the
    service's migrations and their migrator). Each runs the core's
    conformance suite in its own tests (live for Postgres). Beside them,
    composed into no binary, `crates/meta-whatsapp-server-store-mongodb`
    (roadmap S9), a spike: `MongoOutbox`, the `Outbox` port alone on a
    MongoDB replica set through the `mongodb` driver (no `ring`), every
    write a multi-document transaction; it writes the guarded binding's
    document with each insert (MongoDB's snapshot transactions see
    write-write conflicts only) and draws the sequence from its stream's
    document. Its live tests run the conformance suites with it as a
    bundle's outbox beside the memory backend's other ports, whose
    bindings the test fixture writes into the outbox's database
    (`MongoOutbox::record_binding`) until S18 brings the records.
  - `crates/meta-whatsapp-server-http`: what every API adapter shares
    over HTTP (axum through `meta_whatsapp_rs::webhooks::axum`): the
    state (`AppState`, composed from a `Backend`, and the `Grant` its
    composer is handed, the only way an API adapter's handlers reach the
    records, the authorization order and the idempotency engine), the
    listeners' accept loop, telemetry and metrics, authentication before
    the body (the guards and extractors), the §5 renderer of the core's
    errors, the webhook listener (the signature header's shape before
    the body, the places, the body's size and read time, the refusals'
    log, over the core's pipeline), media, and the operations routes.
  - `crates/meta-whatsapp-server-api-axum`: today's `/v1` resource routes
    and the OpenAPI document generated from them (utoipa), with the HTTP
    crate's media and operations groups; permanent, the swap target
    (design D26).
  - `crates/meta-whatsapp-server-api-cratestack` (roadmap S10): the API
    on CrateStack, its contract `schema/api.cstack` (`db = None`,
    procedures only, REST, JSON), compiled with CrateStack's
    `cratestack-api` (the only crate that depends on CrateStack); one
    procedure so far, `version`. S13 brings the rest of the routes,
    S16 makes it the default.
  - `crates/meta-whatsapp-server` (binary `meta-whatsapp-server`): the
    process (configuration, `serve`, the command line), composing one
    API adapter (feature `api-axum`) and the backends the command line
    can open (`store-memory`, `store-postgres`), all three by default;
    with the feature `api-cratestack` (not a default) it compiles the
    CrateStack adapter in, which nothing serves before S13. Every
    command first installs aws-lc-rs as rustls' process-default crypto
    provider (`meta_whatsapp_server::tls`, design D20 (b)): CrateStack
    links rustls' `ring` provider too, and with both rustls cannot pick
    a default by itself.
    It re-exports the moved modules under their old paths
    (`meta_whatsapp_server::api`, `::state`, `::store`, …), and keeps
    the committed `openapi/v1.json`, which its `openapi` command prints.

  ```text
  meta-whatsapp-server (binary) ─┬─► meta-whatsapp-server-api-axum ─► meta-whatsapp-server-http ─┐
                                 ├─► meta-whatsapp-server-api-cratestack ─► (the same, and CrateStack)
                                 ├─► meta-whatsapp-server-http ──────────────────────────────────┤
                                 ├─► meta-whatsapp-server-store-memory ──────────────────────────┤
                                 └─► meta-whatsapp-server-store-postgres ────────────────────────┴─► meta-whatsapp-server-core ─► meta-whatsapp-rs (facade)
  ```

  No store crate depends on the HTTP crates, and the HTTP crate depends
  on no API adapter or backend (dev-dependencies aside: its unit tests
  run on the memory backend). Every log line of a moved module keeps its
  target, `meta_whatsapp_server::<module>` as it was before the split
  (explicit since S7): an operator's filters name them.
- **Ports, and a backend as the unit of swapping.** The core stores
  through ports: `RecordStore` (tenants, keys, bindings),
  `IdempotencyRecords`, `Outbox`, `EventNotifier` (since roadmap M2b:
  what wakes every replica's live event streams on a new event, a
  wake-up only, the outbox staying the source of truth; Postgres
  `LISTEN`/`NOTIFY`, a broadcast in memory), `LeaderLock` (a lease,
  `try_exclusive(name, lease)`), `Janitor` (expired rows nothing else
  deletes) and `SchemaMigrator`. A `Backend` gives all of them, and the
  library's `KvStore` and `ConversationStore`, over one database, because
  they share its guarantees (deleting a tenant reaches its idempotency
  records and its event stream; every outbox insert checks the routing
  again against the bindings, atomically with the insert). The service
  has two, memory and Postgres, and is composed from a backend alone
  (roadmap S4): its state (`AppState::from_backend`) builds the token
  vault and the webhook pipeline on the bundle's stores, `serve_with`
  serves, migrates and closes it, housekeeping runs over it (the core's
  `housekeeping`), and the command line opens it through a
  `BackendFactory`, so no constructor takes a port on its own and a
  backend an integrator brings needs no change to the server. No port
  names a database driver's, an HTTP framework's or an API toolkit's
  type.
- **What every backend guarantees**, as the ports' contracts require it
  (roadmap S2, so that a MongoDB or a CrateStack-models backend cannot
  meet the traits without it; the `meta_whatsapp_server_core::store`
  module documents each): the outbox keeps a row's tenant only while the
  binding it was routed by (a typed `RouteGuard`) still holds, checked
  with the insert; binding a WABA to a missing tenant is
  `BindOutcome::NoSuchTenant`, and a binding and a deletion of one
  tenant serialize; one clock all replicas agree on (the database's,
  else the service's `Clock`, which the core's `Authorizer` takes
  injected); contention is the library's `StorageError::Busy`; purges
  take no lock of their own, under one `LeaderLock` turn per
  housekeeping round; listings are in byte order; each `Backend`
  accessor hands out the same data on every call; and a capability
  (`OwnedNumber`, `OwnedWaba`) writes only to the binding (a
  `BindingEpoch`) and the vault record it was made from, and is made
  only from a token read while that binding held. That last guarantee
  rests on a rule between the bindings and the library's `TokenVault`,
  which no transaction spans: the vault is written for a WABA only by
  its current holder, an attach binds, stores, then confirms (it reads
  its binding again and, moved meanwhile, takes back exactly its own
  write), and every unbind deletes the token before the binding.
  These contracts are executable (roadmap S3):
  `meta_whatsapp_server_core::conformance` (feature `conformance`) runs
  them over a `Backend`, and both in-tree backends pass it in the
  service's tests (Postgres live), as a new backend must.
- **One multi-tenant deployment per Meta app** (the owner's decision D1):
  every merchant onboarded through the app delivers to its one callback
  URL. Tenants are the integrator's ids; a tenant owns WABAs, a WABA owns
  phone numbers, and the business token stays in the library's
  `TokenVault`, keyed by WABA.
- **Two listeners.** The public one serves Meta's webhook and a liveness
  probe, nothing else; the internal one (loopback by default) serves the
  API, readiness, metrics and the OpenAPI document.
- **Credentials** (D2): tenant keys, and platform keys that name a tenant
  per request (`WA-Tenant`), within their allowed set; an admin key for
  `/v1/admin` only. Keys are stored as SHA-256 digests and compared in
  constant time.
- **Ownership before the vault.** Every route that names a number or a
  WABA checks, in this order: the key, the tenant, the scope, that the
  tenant owns the number or WABA (else `404`, the answer for one that does
  not exist), and only then reads the vault and calls
  `Client::with_token`. The library leaves this check to the integrator
  (see [CMS inbox](inbox.md#cms-inbox-meta_whatsapp_rsinbox)); the service is one.
  A token may reach several tenants' WABAs, so an object a path names by
  id (a media id, a template id) must also be the number's or WABA's own,
  established through the number or the WABA (`phone_number_id={pn}` on
  every media call; a template id found in the WABA's own template list).
  The bare id is only used to read its name (a template's, which that
  list is searched by), never to act on it or to answer anything of it;
  one that is not the number's or WABA's is `404` like a missing one. A
  route for a new kind of id (flows, groups, QR codes) owes the same
  check.
- **Errors keep the library's classification.** A Graph failure's error
  code is `ErrorKind::as_str()`; its HTTP status comes from a table the
  service owns, tested over `ErrorKind::ALL` so a new kind cannot fall
  through unmapped; `may_have_been_sent` and `retryable` are
  `Error::may_have_been_sent` and `Error::is_retryable`. Meta's error
  message, title and user texts never reach a response; `graph.details`
  is Meta's text, not the service's, kept only on the routes that opt in
  (never OTP or signup), bounded and without control or format
  characters or line separators.
- **Sends are never repeated behind the caller's back.** The service
  adds no send retries to the library's; a caller's `Idempotency-Key`
  (sends, inbox replies, marking a conversation read, uploads, template
  creation) keeps the answer of a request that
  may have taken effect and replays it, and releases the key only when
  the library's `Error::may_have_been_sent` is `false`. A key's
  fingerprint is the operation and its canonical input (the number or
  WABA as a decoded id, the body canonical), never the request's method
  or path, so a key means the same through every API adapter (design
  D27). Fingerprints are stored with their key but are not stable
  identifiers: records last `WA_SERVER_IDEMPOTENCY_TTL`, and a
  fingerprint derived otherwise after an upgrade answers a repeat across
  it `422 idempotency_key_reused` for that long, never a second send,
  unless the release also matches the fingerprint of before, as S6's
  does for one TTL (`Fingerprint::or_legacy`, until the first
  release).
- **Webhooks in** go through the library's `WebhookHandler` (signature
  before parsing, 3 MiB, the leased `DedupGuard` in the shared
  `KvStore`) into `InboxSink`, then the service's event outbox, one
  stream of sequences per tenant. Routing to a tenant is an allow-list:
  the tenant bound to the event's number or WABA since before Meta dated
  it, for the event types the service reviewed; everything else is an
  operator-only row.
- **Storage** is Postgres (memory only in development). The service's
  tables are `wa_server_*` with their own migration history, run with the
  library's migrations under an advisory lock of the service's own;
  migrations are expand-then-contract so replicas of two versions can
  share a database during a rolling deploy.
