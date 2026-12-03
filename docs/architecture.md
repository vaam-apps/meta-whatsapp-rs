# meta-whatsapp-rs architecture

This is the spec. Code that disagrees with it is a bug in one of the two;
fix whichever is wrong, in the same PR. For task-oriented integration
walkthroughs (Meta setup, onboarding, inbox, OTP, production), see the
[integrator guides](guides/README.md).

A short arc42 description, one page per section, is in
[architecture/README.md](architecture/README.md).

## Goals

A Rust toolkit for Meta's WhatsApp Business Platform that serves three
concrete products:

1. **E-commerce marketing** — templates (create, get approved, send), the
   Marketing Messages API, In-App Signup opt-ins, catalogs and product
   messages, delivery/read analytics, respecting opt-outs (`131050`) and
   per-user marketing limits (`131049`).
2. **CMS in-app chat** — each merchant onboards *their own* WhatsApp number
   through **Embedded Signup**; their customers' messages arrive by
   webhook, are stored per conversation, streamed live to the merchant's
   inbox UI, and answered with the merchant's business token, inside the
   24-hour customer service window (templates outside it).
3. **Authentication** — OTP over authentication templates (copy code,
   one-tap, zero-tap), issued, stored hashed, verified with attempt limits.

## Layout

```
crates/
  meta-whatsapp-core       error tree, ids, config, ports (traits), open_enum!. No I/O, no runtime.
  meta-whatsapp-client     Graph API client; one module per endpoint family.
  meta-whatsapp-webhooks   verify, parse, normalize, dedup, dispatch; axum router (feature).
  meta-whatsapp-adapters   port implementations: reqwest, memory/Postgres/SQLite/Redis stores, sinks.
  meta-whatsapp-typst      Typst → PDF/PNG for document and image messages.
  meta-whatsapp-bot        bot framework over webhooks: commands, guards, cooldowns, middleware,
                           compile-time plugins, Markdown → WhatsApp formatting, paced broadcasts.
  meta-whatsapp-rs         facade: re-exports, prelude, `client(token)`, the CMS inbox,
                           feature flags, runnable examples. What integrators depend on.
  meta-whatsapp-server-core  the service's framework-free core: its domain, authorization,
                           error model as data, and the ports its backends implement.
  meta-whatsapp-server-store-memory    the service's memory backend (development).
  meta-whatsapp-server-store-postgres  the service's Postgres backend and its migrations.
  meta-whatsapp-server-store-mongodb   a spike: the service's event outbox on a MongoDB
                           replica set, composed into no binary (roadmap S9).
  meta-whatsapp-server-http  the service's HTTP layer: listeners, authentication before
                           the body, the error renderer, Meta's webhook, media, operations.
  meta-whatsapp-server-api-axum  the service's /v1 routes on axum and their OpenAPI document.
  meta-whatsapp-server-api-cratestack  the service's API on CrateStack (a .cstack schema of
                           procedures): one procedure since roadmap S10, served by nothing yet.
  meta-whatsapp-server-store-cratestack  a spike: one CrateStack model on Postgres, called as the
                           system principal, composed into no binary (roadmap S11).
  meta-whatsapp-server     the HTTP service (a binary composing the crates above by its Cargo
                           features, on the facade and the core; the MongoDB spike aside):
                           tenants, keys, the /v1 API for apps not written in Rust. See
                           "Service" below.
.xtask                     repo automation (`cargo xtask meta-docs`): a workspace of its own,
                           with its own Cargo.lock, excluded from the root one, so its ureq
                           (rustls with `ring`) never enters a library or test build.
tools/docs-mcp             the docs MCP server (`just docs-mcp`): the docs and skills over MCP's
                           stdio transport. A binary on serde_json alone, a member of the
                           root workspace but not a default one; nothing depends on it.
```

Dependency rule: every library crate depends on `meta-whatsapp-core`; no
library crate depends on `meta-whatsapp-rs`; binaries may, and the
[service](service.md#service-meta-whatsapp-server)'s crates do: they depend on
`meta-whatsapp-rs` and on each other, never on another crate of the
library, reaching axum and sqlx through the facade's re-exports, as an
outside integrator would; no library crate depends on a service crate;
`meta-whatsapp-client` and `meta-whatsapp-webhooks` never depend on each
other or on `meta-whatsapp-adapters` (except as a dev-dependency for
tests); `meta-whatsapp-bot` sits above both and depends on core, client
and webhooks only, never on the adapters (dev-dependency aside) or the
facade, which re-exports it behind its `bot` feature. An adapter never
leaks its library's types through a port.

## Ports (`meta-whatsapp-core`)

| Port | Methods | Contract lives in |
| --- | --- | --- |
| `transport::HttpTransport` | `send`, `send_streaming` | rustdoc; non-2xx is *not* an error at this layer |
| `store::KvStore` | `get`, `put`, `put_if_absent`, `compare_and_swap`, `delete` | `meta_whatsapp_adapters::store::conformance` (executable) |
| `store::ConversationStore` | `append`, `append_synced` (a batch of coexistence history: no window, never unread), `fill_media_placeholder`, `revoke` (number and direction scoped, never the conversation; the content kept; a tombstone, history only, when the message is not stored yet), `update_status` (scoped: `phone_number_id, id, status, at, error`), `messages`, `conversations`, `mark_read`, `last_inbound_at`; `message` (the lookup, scoped: `phone_number_id, id`, never another number's); `record_window_event`, `window_events` (a call or a standby message that reopens the window: never history, never the summary); `set_thread_owner`, `thread_owner` (Conversation Routing: the latest record wins); `put_contact`, `remove_contact`, `contact`, `contacts` (the coexistence address book; a removal is kept, key and time only, so an older sync arriving after it is refused); `link_identity`, `identity_links` (two identities of one person on one number, as Meta reports a BSUID or number change); `identities` (a person's keys on one number: the closure over the synced contacts and the links, read only); `erase_all` (a person on one number, deleted: every record under their keys, the contacts and links naming them, and their messages in groups redacted or deleted per the store's `ErasureMode`); `purge_before` (by age, one number or all); `trim_conversations` (a cap on each conversation's history: its newest rows kept, every row counting, the summary deleted when its latest message goes; one number or all); `erase` (one key), `erasure_mode`, `retention`, `apply_retention` (provided: redact group messages and keep everything unless the adapter is configured) | `meta_whatsapp_adapters::store::conversation_conformance` (executable) |
| `sink::EventSink<E>` | `deliver` | rustdoc |
| `clock::Clock` | `now` | — |
| `media::MediaConverter` | `convert` (a `MediaInput` into a `TargetFormat`: `OggOpus`, a voice message's mono Ogg Opus, uploaded as `audio/ogg`; `StaticSticker`, a static WebP sticker, and `AnimatedSticker`, an animated one, both `image/webp`; `Jpeg` and `Png`, 8-bit images, `image/jpeg` and `image/png`; `TargetFormat::max_bytes` is core's own `media::AUDIO_MAX_BYTES`, `media::STATIC_STICKER_MAX_BYTES` (100 000), `media::ANIMATED_STICKER_MAX_BYTES` (500 000) and `media::IMAGE_MAX_BYTES` (5 000 000: Meta's figures read as decimal), kept within the client's upload table by `every_target_format_is_what_the_upload_check_takes`) | rustdoc; `meta-whatsapp-client` re-exports it from `client::media` (`Media::upload_converted`) |

Typed stores are built **on `KvStore`**, never as new ports: token vault,
OTP challenges, webhook dedup, Embedded Signup sessions, bot cooldowns,
the bot's durable jobs. An adapter author implements five methods once
and every feature works.

What the inbox keeps about a conversation beside its messages (window
events, thread ownership, the coexistence address book, the links
between a person's identities) is on `ConversationStore` itself, not on
`KvStore`: it is keyed like the history, and an erasure must reach it in
the same step. Its personal data is the records keyed by a contact; a
person also appears in group conversations (a message's `sender`: the
BSUID, else the phone number, of an inbound message, a column on
Postgres) and in other conversations' payloads (a quoted message, a
shared contact card), which no erasure reaches. A person has several
keys on one number (a history thread under their phone number, live
messages under their BSUID, an earlier BSUID), so erasure is by person
(design D30): `identities(key)` collects the keys the store connects,
and `erase_all(phone_number_id, keys)` deletes, in one step, every
record under them, the synced contacts and identity links naming them,
and their group messages, redacted in place (the default) or deleted
(`ErasureMode`, a setting per store, design D31); `erase(key)` is its
one-key case. There is no erasure across numbers: a `wa_id` is the same
on every number, so one would delete other businesses' customers. What
it does not reach, and what an integrator does about it, is in
[cms-inbox.md § 8](guides/cms-inbox/erasure.md#8-erasing-a-customer-and-retention)
and [production.md § 8](guides/production/retention.md#8-retention-and-erasure-on-postgres):
quotes and contact cards in other people's messages, the ids of redacted
group messages, identities nothing connects, the webhook dedup markers
(kept on purpose: they stop Meta's redeliveries from recording the data
again), the service's outbox and idempotency answers, the webhook dead
letters (their own store, with their own index and `erase`: the facade's
`erasure::Eraser` erases a person from both, roadmap L21a), integrators'
copies, dead Postgres rows, WAL, replicas and backups, logs, and Meta's
side; and records created again after the erasure. Retention is set per
store (design D10): the adapters take a `Retention` (`with_retention`,
keep by default) that `apply_retention(now)` applies; nothing purges on
its own, and a caller with another policy calls `purge_before` with its
own cutoff. A cap on each conversation's history is `trim_conversations`;
the bot framework schedules both (`meta_whatsapp_bot::retention`,
`RetentionPolicy` and `RetentionSweeper`, roadmap B4).

## Stable identifiers

See [The stable identifiers](stable-identifiers.md#stable-identifiers).

## Error tree

See [The error tree](error-tree.md#error-tree).

## Client (`meta-whatsapp-client`)

See [How the client works](client.md#client-meta-whatsapp-client).

### The `#[non_exhaustive]` rule

See [How the client works](client.md#the-non_exhaustive-rule).

### Retries

See [How the client works](client.md#retries).

### Credentials never leave Meta

See [How credentials stay with Meta](credentials.md#credentials-never-leave-meta).

## Feature modules

See [The feature modules](feature-modules.md#feature-modules).

### Messages (`meta_whatsapp_client::messages`)

See [The feature modules](feature-modules.md#messages-meta_whatsapp_clientmessages).

### Media (`meta_whatsapp_client::media`)

See [The feature modules](feature-modules.md#media-meta_whatsapp_clientmedia).

### Templates (`meta_whatsapp_client::templates`)

See [The feature modules](feature-modules.md#templates-meta_whatsapp_clienttemplates).

### Authentication (`meta_whatsapp_client::authentication`)

See [The feature modules](feature-modules.md#authentication-meta_whatsapp_clientauthentication).

### Embedded Signup (`meta_whatsapp_client::embedded_signup`)

See [How the Embedded Signup module onboards](embedded-signup-module.md#embedded-signup-meta_whatsapp_clientembedded_signup).

### In-App Signup (`meta_whatsapp_client::signups`), WABA (`waba`), phone numbers (`phone_numbers`), business profile, QR codes, block users, commerce, analytics, marketing (MM API), flows, groups, calling, thread control (`thread_control`)

See [The feature modules](feature-modules.md#in-app-signup-meta_whatsapp_clientsignups-waba-waba-phone-numbers-phone_numbers-business-profile-qr-codes-block-users-commerce-analytics-marketing-mm-api-flows-groups-calling-thread-control-thread_control).

## Webhooks (`meta-whatsapp-webhooks`)

See [How the webhooks crate works](webhooks-crate.md#webhooks-meta-whatsapp-webhooks).

## Adapters (`meta-whatsapp-adapters`)

See [How the adapters work](adapters.md#adapters-meta-whatsapp-adapters).

## CMS inbox (`meta_whatsapp_rs::inbox`)

See [How the CMS inbox works](inbox.md#cms-inbox-meta_whatsapp_rsinbox).

## Bot framework (`meta-whatsapp-bot`)

See [How the bot framework works](bot-framework.md#bot-framework-meta-whatsapp-bot).

## Typst (`meta-whatsapp-typst`)

Render a Typst source with JSON inputs (`sys.inputs.data`, read with
`json(bytes(sys.inputs.data))`) to PDF or PNG, with bundled fonts so output
is byte-identical on every machine. `today()` comes only from
`Renderer::with_today` (never the system clock). The world is a sandbox: no
file reads beyond the main source, no packages, no network; PNG size is
bounded (`MAX_PNG_PIXELS`) and ppi validated before any allocation; the main
file is always `/main.typ` (typst interns file ids process-wide). Ships templates for
e-commerce: `invoice`, `receipt` (order confirmation), `voucher` (coupon /
gift card image for marketing headers). Output is bytes + MIME + filename,
ready for `media().upload()` and a document/image message or template
header. Never renders OTP codes (those go through authentication
templates only).

## Service (`meta-whatsapp-server`)

See [How the service is built](service.md#service-meta-whatsapp-server).

## Verification

`just ci` is the gate (lint, check, test, doc, per-feature builds, deny,
live adapter tests). CI runs exactly it. See `AGENTS.md`.
