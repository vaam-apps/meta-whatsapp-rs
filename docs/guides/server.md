# Run the service: meta-whatsapp-server

Apps not written in Rust (a Medusa store in TypeScript, a CMS backend in
any stack) use meta-whatsapp-rs through **meta-whatsapp-server**, an HTTP
service built on the library. This guide runs it, configures it, creates
tenants and keys, and makes a first authenticated call. The design, with
its reasons and the owner's decisions, is
[docs/design/server.md](../design/server.md); the rules it keeps are in
[architecture.md](../service.md#service-meta-whatsapp-server).

> **What exists today (milestones M1a, M1b and M1c, M2a, M2b, M2g, M3a and M3c).** Tenants, API
> keys, the admin API, attaching the platform's own WhatsApp Business
> Accounts (WABAs), the numbers and business profile routes, vault key
> rotation, sending messages (with idempotency keys), read receipts,
> media upload, verified download and delete, template listing, creation
> and deletion, and since M5b their edits, unpausing, comparison,
> archiving, the Template Library, migrations and template groups,
> commerce settings and the catalog's reads, QR codes, analytics and the
> block list (M5g), per-tenant rate limits, Meta's webhooks into the inbox
> and the event outbox, polling events (`GET /v1/events`), one event by
> id and live events as Server-Sent Events (M2b), the inbox's
> conversations, history and replies (M2a), its window, read route and
> messages by id (M2g), OTP codes with per-tenant settings and
> authentication templates (M3c), Embedded Signup in both partner
> modes, its attempts and their resumption, and offboarding (M3a),
> hosted Embedded Signup, several WABAs in one signup and pre-verified
> numbers (M3f), health, metrics and the OpenAPI document. **Not yet**: webhooks to
> your backend (M2), zero-tap templates and
> template previews (M3g), the Docker image and the TypeScript client
> (M4).
> [coverage.md](../coverage.md) tracks it.

## The shape of it

One deployment serves one Meta app, for many tenants (your merchants, or
your store). It has two listeners:

| Listener | Default bind | Serves | Who reaches it |
| --- | --- | --- | --- |
| public | `127.0.0.1:8080` | `GET /webhooks/meta` (Meta's subscription check), `POST /webhooks/meta` (Meta's deliveries), `POST /webhooks/flows/{waba_id}` (Meta's Flows data endpoint, with `WA_SERVER_FLOWS_PRIVATE_KEY`; [Flows](server/flows.md#flows)), `GET /livez` | Meta, through your HTTPS ingress |
| internal | `127.0.0.1:8081` | the `/v1` API, `/v1/admin`, `/livez`, `/readyz`, `/metrics`, `/v1/openapi.json`, `/v1/version` | your backends and operators, on the private network only |

Both default to loopback; in a container, set them to `0.0.0.0:…`
explicitly and keep the internal one off the internet (a network policy
admitting your backends). The service answers no CORS request: browsers
never call it, your backend does.

## Build and run

There is no image yet (M4). Build the binary from this repository:

```bash
cargo build --release -p meta-whatsapp-server
./target/release/meta-whatsapp-server --help
```

The binary composes the service's crates by its Cargo features, all on
by default but `api-cratestack`:

| Feature | Compiles in | Without it |
| --- | --- | --- |
| `api-axum` | the `/v1` API and its OpenAPI document (`meta-whatsapp-server-api-axum`) | the build fails: it is the API adapter the internal listener serves |
| `store-postgres` | the Postgres backend and its migrations (`meta-whatsapp-server-store-postgres`), and sqlx | a set `DATABASE_URL` is refused at start, naming the feature |
| `store-memory` | memory storage, `WA_SERVER_ENV=development` only (`meta-whatsapp-server-store-memory`) | development without `DATABASE_URL` is refused at start, naming the feature |
| `api-cratestack` (not a default; its name is pending the owner's confirmation before the first release) | the CrateStack API adapter (`meta-whatsapp-server-api-cratestack`, [roadmap](../roadmap.md) S10): one procedure, `version`, which nothing serves yet; CrateStack and its dependencies, `ring` among them | nothing changes: no route uses it before S13 |

Every command first installs aws-lc-rs as rustls' process-default
crypto provider, unless one is installed already (`meta_whatsapp_server::tls`,
design D20 (b)): a build with `api-cratestack` compiles both of rustls'
providers in, `ring` through CrateStack's HTTP client, and rustls cannot
choose between them by itself. An integrator who runs the service from
their own binary without `cli::run_with` calls
`tls::install_default_provider()` first, or installs the provider they
prefer before it; the rustdoc of `serve::serve` and its siblings says so
too. Postgres TLS needs it as well in that build: sqlx names its
provider itself (aws-lc-rs), but with `sslmode=verify-ca` it builds the
certificate verifier from the process default, and panics without one.

A production binary without memory storage, or a development one
without sqlx in its build:

```bash
cargo build --release -p meta-whatsapp-server --no-default-features --features api-axum,store-postgres
cargo build --release -p meta-whatsapp-server --no-default-features --features api-axum,store-memory
```

The HTTP layer every API adapter shares (listeners, authentication,
the error body, Meta's webhook, media, health and metrics) is
`meta-whatsapp-server-http`, always compiled in. A database migrated by
an earlier binary is the same database to this one: the migrations,
their history table and their lock did not change when the crates
split (roadmap S7).

The commands:

| Command | Does |
| --- | --- |
| `meta-whatsapp-server serve` | validates the configuration, migrates (unless `WA_SERVER_MIGRATE=skip`), serves both listeners until `SIGTERM` |
| `meta-whatsapp-server migrate` | creates or upgrades the tables, then exits (for a one-off job) |
| `meta-whatsapp-server openapi` | prints the OpenAPI 3.1 document |
| `meta-whatsapp-server healthcheck` | exits 0 when the internal listener's `/livez` answers 200 |
| `meta-whatsapp-server doctor` | checks the configuration, the database, the app's webhook subscription and the tokens, read-only; exits non-zero on a failure ([below](server/operations.md#check-a-deployment-doctor)) |
| `meta-whatsapp-server admin create-admin-key [--expires-at …]` | mints an admin key and prints it once |
| `meta-whatsapp-server admin create-platform-key --tenants '*' --scopes numbers [--expires-at …]` | mints a platform key and prints it once |
| `meta-whatsapp-server admin list-keys [--tenant <id>]` | lists the admin and platform keys (or a tenant's), never a secret |
| `meta-whatsapp-server admin revoke-key <key_id>` | revokes a key of any kind |
| `meta-whatsapp-server vault rotate` | re-encrypts every WABA's token under the active vault key (as `POST /v1/admin/vault/rotate`, without its request deadline; Postgres only: memory storage is per process) |
| `meta-whatsapp-server webhooks reseal` | seals every webhook endpoint's secret and previous secret again under the active data key (as `POST /v1/admin/webhooks/reseal`, without its request deadline; Postgres only); prints counts and endpoint ids, never a secret; exits non-zero until none is unreadable or changed meanwhile ([below](server/webhooks-out.md#rotating-the-data-key)) |

## The parts

The rest of this guide is one page per part of the service.

- [Configure the service](server/configure.md): Configure.
- [Storage, tenants and keys](server/tenants-and-keys.md): Storage and migrations; Tenants and keys; A first call.
- [Send messages](server/send-messages.md)
- [Media](server/media.md)
- [Templates](server/templates.md)
- [Flows](server/flows.md)
- [Payments and commerce](server/payments-and-commerce.md): Payments; Commerce, QR codes, analytics and the block list.
- [Groups](server/groups.md)
- [Calling](server/calling.md)
- [Partner APIs](server/partner-apis.md)
- [Conversation routing and broadcasts](server/routing-and-broadcasts.md): Conversation routing; Broadcasts.
- [The bot](server/bot.md)
- [The inbox and erasure](server/inbox.md): The inbox; Erasing a customer.
- [OTP](server/otp.md)
- [Embedded Signup](server/embedded-signup.md)
- [Registration and profile](server/registration-and-profile.md): Registration and the two-step PIN; Profile picture and display name.
- [Number settings](server/number-settings.md)
- [Marketing messages](server/marketing.md): Marketing Messages API, max price and welcome message sequences.
- [Rate limits, the contract and errors](server/contract.md): Rate limits; The contract; Errors.
- [Receiving Meta's webhooks](server/webhooks-in.md)
- [Webhooks out](server/webhooks-out.md)
- [Doctor and operations](server/operations.md): Check a deployment: doctor; Operations.

## Repeating a request safely

### Idempotency keys

Sends, uploads, template creation and a display name's request take an `Idempotency-Key` header (1
to 255 visible ASCII characters), scoped to the tenant. Derive it from
your own records (`order:1234:shipped`) and set `callback_data` to the
same. With one:

- the same key and request never reach Meta twice: a repeat gets the
  first answer back, byte for byte, with `Idempotent-Replayed: true`,
  including a `504 timeout` (the message may have gone out: reconcile
  through its status events, never with a new key);
- an answer that proves nothing was sent (`may_have_been_sent: false`: a
  validation refusal, a 4xx from Meta such as `409
  customer_service_window_closed`, throttling) **releases** the key, so
  you may repeat the request with it once the cause is fixed;
- the same key with another request is `422 idempotency_key_reused`; a
  repeat while the first still runs `409 idempotency_in_progress`; a
  repeat after the first died mid-way (its lease, twice the Graph
  timeout, ran out) `409 outcome_unknown`, `may_have_been_sent: true`,
  never a new send.

Answers are kept `WA_SERVER_IDEMPOTENCY_TTL` (24 hours), then the key is
free again.

What "the same request" means: the operation and what it acts on, never
how its path is spelled. A key covers the operation (a send, an upload,
a template creation), the number or WABA its path names, read as an id
(`/v1/numbers/106540352242922/messages` and the same path with the
digits percent-encoded are one request), and the body: a JSON body as
JSON (key order and whitespace do not count; `1` and `1.0` are two
bodies), an upload as its type, its file name as the service sends it to
Meta (cleaned: `résumé.pdf` goes as `r_sum_.pdf`) and its file. The same key and body on another of your numbers,
or for another operation, is `422 idempotency_key_reused`.

> **Changed before the first release** (roadmap S6, design D27): before
> it, a key covered the request's method, its path as sent and its
> body. **Keys claimed before the upgrade keep replaying:** a repeat of
> the same request, spelled as it was then (the same path, the same
> body), still gets the kept answer, for as long as the record lives
> (`WA_SERVER_IDEMPOTENCY_TTL` after the first request, 24 hours by
> default), because the service also matches the fingerprint of then;
> with another body it is `422 idempotency_key_reused`, as before. Two
> limits of that window: a repeat of an old key under another spelling of
> its path (percent-encoded digits) is `422`, as it was before the
> upgrade; and during a rolling deploy, a key claimed by an upgraded
> replica and repeated on one not yet upgraded is `422` there (the old
> release knows only the old fingerprint), never a second send. Treat a
> `422 idempotency_key_reused` on a key you reused on purpose as "this
> key was used": reconcile the first request through its status events,
> and do not resend it under a new key unless you know it never went out.

## Not yet

Re-sealing the webhook endpoints under a new data key (a previous key
keeps opening them), and an endpoint for several tenants (M2c's gaps);
disconnection by Meta's webhooks (and its
`number_disconnected`); clearing a lost credit share and the coexistence routes (M3b); zero-tap
authentication templates and template previews (M3g); the
Docker image, a Compose file, the documents route and the TypeScript
client (M4). The tenants' OTP settings have their own route
(`/v1/admin/tenants/{id}/otp`); per-tenant rate limits are not
settable: they are the deployment's, for every tenant. The design's TOML file of
non-secrets (`WA_SERVER_CONFIG`) is not read (set, it stops the start),
and OpenTelemetry export is not wired. The `/v1/version` revision reads
`unknown` unless the build sets `META_WHATSAPP_RS_REVISION`.
