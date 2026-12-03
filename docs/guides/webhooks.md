# Webhooks

**Goal:** a public endpoint that accepts Meta's deliveries for every WABA
your app serves, verifies them, records each event once, answers fast, and
alerts you when an account or template needs attention.

Example: [`cms_inbox.rs`](../../crates/meta-whatsapp-rs/examples/cms_inbox.rs) (its
`/webhook` routes). Agent skills:
[`meta-whatsapp-rs-webhook-endpoint`](../../skills/meta-whatsapp-rs-webhook-endpoint/SKILL.md),
[`meta-whatsapp-rs-webhook-events`](../../skills/meta-whatsapp-rs-webhook-events/SKILL.md) (the full event
table is its [references/events.md](../../skills/meta-whatsapp-rs-webhook-events/references/events.md)),
[`meta-whatsapp-rs-live-updates`](../../skills/meta-whatsapp-rs-live-updates/SKILL.md).

```text
POST ─► X-Hub-Signature-256 present and well-formed? (else 401 before the body is read)
     ─► body limit (3 MiB) ─► signature over the raw bytes (any of N app secrets)
     ─► parse ─► Vec<WebhookEvent> ─► per event: dedup claim ─► your EventSink ─► dedup done
     ─► 200 only when every event was delivered, was a duplicate, or was dead-lettered (§ 9)
```

## 1. On Meta's side

- **Callback URL:** public, HTTPS, valid certificate (self-signed ones are
  not supported). Mutual TLS is available per app if you want to restrict
  who can connect.
- **Verify token:** a random string you choose. When you save the callback
  URL or the token in the App Dashboard (the WhatsApp use case's
  **Configuration** panel), Meta sends a `GET` with `hub.mode`,
  `hub.verify_token` and `hub.challenge`; the endpoint must echo the
  challenge with a `200`.
- **Fields:** subscribe to what you use (section 5). `messages` needs the
  `whatsapp_business_messaging` permission; every other field
  `whatsapp_business_management`.
- **Per WABA:** your app also has to be subscribed to each WABA
  (`POST /{waba}/subscribed_apps`). Embedded Signup does this for merchants.
  For your own WABA, check `client.waba(waba_id).subscribed_apps().await?`
  and call `subscribe_app(None)` if your app is missing.

Meta's pages:
[webhooks/overview](https://developers.facebook.com/documentation/business-messaging/whatsapp/webhooks/overview),
[webhooks/create-webhook-endpoint](https://developers.facebook.com/documentation/business-messaging/whatsapp/webhooks/create-webhook-endpoint),
[webhooks/override](https://developers.facebook.com/documentation/business-messaging/whatsapp/webhooks/override),
[throughput](https://developers.facebook.com/documentation/business-messaging/whatsapp/throughput).

## 2. The endpoint (axum)

```rust
use std::sync::Arc;
use meta_whatsapp_rs::prelude::*;

let handler = WebhookHandler::builder(
    SignatureVerifier::new(vec![AppSecret::new(app_secret)])?, // refuses an empty list or a blank secret
    VerifyToken::new(verify_token),
    Arc::new(sink), // Arc<dyn EventSink<WebhookEvent>>, section 3
)
.dedup(DedupGuard::new(kv.clone())) // a KvStore shared by every instance, section 4
.build();
handler.check()?; // a blank verify token stops the boot

// The axum the router is built with, re-exported: no axum dependency of your own.
let app = meta_whatsapp_rs::webhooks::axum::Router::new().nest("/webhooks/whatsapp", meta_whatsapp_rs::webhooks::router(Arc::new(handler)));
```

- `router` serves `GET` (verification) and `POST` (deliveries) and sets the
  body limit to the handler's (`DEFAULT_MAX_BODY_BYTES`, 3 MiB; Meta
  documents payloads up to 3 MB), replacing axum's 2 MiB default. Change it
  with `.max_body_bytes(n)` on the builder, not with a layer in front.
- The signature is over the **raw bytes**: nothing in front of this route
  may parse, decompress or re-serialize the body.
- A blank app secret fails at startup (`SignatureVerifier::new`). The
  builder cannot fail, so a blank verify token (empty or only
  whitespace) would make every verification answer `403`, but only when
  one arrives: `handler.check()` reports it at startup instead, as a
  `ConfigError` whose text names no part of the token. It is yours to
  call; nothing calls it for you. Read both from your secret store.

| Outcome | Answer | Meta then |
| --- | --- | --- |
| delivered, duplicate, or signed but unparseable (`Unparsed`) | `200` | stops |
| missing or malformed signature header (answered before the body is read) | `401` | retries |
| wrong signature | `401` | retries |
| body over the limit | `413` | retries |
| another request is delivering one of the events (`ClaimInFlight`) | `503` | retries later |
| your sink or the dedup store failed | `500` | retries for up to 7 days |
| `GET` with a wrong token or mode | `403` | shows an error in the dashboard |

Anything but `200` makes Meta redeliver the **whole batch**.

### Another framework

Call the handler yourself and answer the same way. `VerificationQuery`
deserializes from the query string (it uses Meta's `hub.*` names). For a
`POST`, look at the signature header before reading the body, as `router`
does: `meta_whatsapp_rs::webhooks::SIGNATURE_HEADER` (`x-hub-signature-256`) is
available without the `axum` feature. Without it, answer `401` at once;
otherwise read the raw body with a limit of `handler.max_body_bytes()`
(`413` over it) and pass both to `deliver`, which takes the header as an
`Option<&str>` and checks its shape and the signature.

```rust
use meta_whatsapp_rs::core::error::WebhookError;
use meta_whatsapp_rs::webhooks::{DeliveryReport, VerificationQuery};

fn answer_get(handler: &WebhookHandler, query: &VerificationQuery) -> (u16, String) {
    match handler.verify(query) {
        Ok(challenge) => (200, challenge), // send as text/plain
        Err(_) => (403, String::new()),
    }
}

fn status_of(result: &meta_whatsapp_rs::Result<DeliveryReport>) -> u16 {
    match result {
        Ok(_) => 200,
        Err(Error::Webhook(
            WebhookError::MissingSignature | WebhookError::MalformedSignature | WebhookError::SignatureMismatch,
        )) => 401,
        Err(Error::Webhook(WebhookError::PayloadTooLarge { .. })) => 413,
        Err(Error::Webhook(WebhookError::ClaimInFlight)) => 503,
        Err(_) => 500,
    }
}
// POST: no SIGNATURE_HEADER → 401 without reading the body; else read at most
// handler.max_body_bytes() and answer status_of(&handler.deliver(Some(signature), &raw_body).await)
```

## 3. Answer fast: what the sink does

Meta expects a median answer under 250 ms and fewer than 1 % over one
second, delivers concurrently, and asks you to size for about three status
webhooks per outbound message plus one per inbound message. The handler
answers only after your sink returns, so the sink must be quick and must
persist what cannot be lost.

```rust
use async_trait::async_trait;
use meta_whatsapp_rs::adapters::sink::{BroadcastSink, ChannelMode, FanoutSink, channel};
use meta_whatsapp_rs::core::error::SinkError;
use meta_whatsapp_rs::webhooks::fields::MessageContent as Inbound;

#[derive(Debug)]
struct Orders; // holds your pool

#[async_trait]
impl EventSink<WebhookEvent> for Orders {
    async fn deliver(&self, event: WebhookEvent) -> Result<(), SinkError> {
        match &event {
            WebhookEvent::StatusUpdated { status, .. } => {
                // `callback_data` you set on the send comes back here.
                if let Some(tag) = status.biz_opaque_callback_data.as_deref() {
                    record_delivery(tag, status.status.as_str()).await?; // idempotent upsert
                }
            }
            WebhookEvent::MessageReceived { message, .. } => {
                if let Inbound::Order(cart) = &message.content {
                    record_cart(&message.id, cart).await?; // keyed by message id
                }
            }
            _ => {}
        }
        Ok(())
    }
}

let (worker, jobs) = channel::<WebhookEvent>(1024); // slow side effects, run by a task reading `jobs`
let sink = FanoutSink::new()
    .with(Orders)                                        // durable: its error → 500 → Meta retries
    .with(BroadcastSink::from_sender(live.clone()))     // live UI, never fails
    .with(worker.with_mode(ChannelMode::TryOrFail));     // full queue → 500 instead of waiting
```

- **A sink error that can never succeed** holds back its batch: Meta
  redelivers the whole body (the events after the failing one too) for 7
  days, then drops it. Keep permanent failures out of the sink path
  (`InboxSink` records content exactly, and the stores keep it, U+0000
  included, for that reason), and for the rest return
  `SinkError::permanent(e)` from your sink and give the handler a
  dead-letter store: [section 9](#9-dead-letters).
- **At least once.** The dedup guard removes Meta's retries, but a sink call
  that outlasts the lease, or a batch redelivered after one fanned-out sink
  failed, reaches the others again. Make every sink idempotent (key by
  message id or callback data).
- `ChannelSink` answers `Ok` once the event is **queued**: a crash loses the
  queue. Put only work you can lose or rebuild behind it, or write to a
  durable queue (an outbox table) inside your own sink.
- The CMS inbox persists with `InboxSink`: see [cms-inbox.md](cms-inbox.md).

## 4. Deduplication

Meta retries failed deliveries for 7 days and sends the same notification
to every app subscribed to a WABA. `DedupGuard::new(kv)` leases a claim per
event (60 s, `DEFAULT_CLAIM_LEASE`) before the sink, marks it done after
(kept 7 days and 1 hour, `DEFAULT_DEDUP_TTL`), and releases it when the
sink fails. A retry that meets a live lease gets `503`; one that finds a
lease left by a crashed request delivers after the lease expires.

| Store | Use |
| --- | --- |
| `MemoryKvStore` | one instance; each instance deduplicates alone, and a restart forgets |
| `PostgresKvStore` | production; call `purge_expired()` every few minutes to hourly (one row per event) |
| `RedisKvStore` | production; persistence on, eviction policy `noeviction` only (a `volatile-*` policy silently evicts dedup markers, then Meta's retries are delivered twice) |

Keep sink calls well under the lease (`.with_lease(d)` to change it).
`ErrorReported` and `Unparsed` events have no dedup key and are delivered
every time.

## 5. Which events matter

`WebhookEvent` is non-exhaustive: keep a `_` arm.

| Event (field) | E-commerce | CMS |
| --- | --- | --- |
| `MessageReceived` (`messages`) | replies, button taps, carts (`Order`) | the inbox |
| `StatusUpdated` (`messages`) | delivery of order updates; `errors` carry 131049/131050 | ticks in the inbox |
| `UserPreferenceChanged` (`user_preferences`) | marketing stop/resume | — |
| `TemplateStatusUpdated`, `TemplateQualityUpdated`, `TemplateCategoryUpdated` | template health | merchants' templates |
| `AccountUpdated` (`account_update`) | restrictions, violations | also onboarding and offboarding; for `Partner*` events `waba_id` comes from `waba_info` (the entry id is a business portfolio, kept as `entry_id`), and a partner app event without one has none |
| `PhoneNumberQualityUpdated`, `BusinessCapabilityUpdated`, `AccountAlert` | limits and quality | per merchant |
| `CallUpdated`, `CallStatusUpdated` (`calls`) | call events and the status of the business's calls (`meta-whatsapp-rs-groups-and-calling`) | `InboxSink` records the ones that reopen the 24-hour window (the customer's call, answered or not; the customer accepting yours: `calling/pricing`) as window events, so `Inbox::reply` answers a customer who called ([cms-inbox.md](cms-inbox/window.md#5-the-24-hour-window-in-the-ui)) |
| `UserIdChanged` (`user_id_update`) | a customer's BSUID changed | `InboxSink` links the previous BSUID, and the update's phone number, to the current one, so an erasure finds both; the conversations are not merged |
| `UserActionReported` (`messages`, `user_actions`) | Marketing Messages API link clicks (body or call-to-action); no user or message named, correlate by `click_id` | — |
| `ThreadControlChanged` (`messaging_handovers`), `StandbyObserved` (`standby`) | Conversation Routing: you gained (`control_passed`) or lost (`control_taken`) a thread; a copy of a thread you only observe | no API reports the owner: keep it yourself from the handovers, the messages you receive (owner) and the standby copies (not owner), your own `release` (no event) and 24 hours of user inactivity (the thread goes idle), per `conversation-routing/thread-control`; never answer a standby copy; `InboxSink` tracks it for the inbox (`Inbox::thread_owner`; `Inbox::reply` refuses while another app owns the thread; [cms-inbox.md](cms-inbox/routing.md#conversation-routing-who-owns-the-thread), `OPEN_QUESTIONS.md` #44) |
| `Unknown`, `Unparsed` | a field or shape this version does not type (an `account_update` that did not parse keeps its `waba_info.waba_id` as `waba_id`) | same |

Key customers by their business-scoped user id (`contact.user_id`): since
2026 the phone number (`wa_id`) may be absent.

## 6. Security: verification, signatures, replay

- The verify token and the signature are compared in constant time.
  `SignatureVerifier::new` takes several app secrets, each tried, so
  deliveries signed with the old secret still verify while you roll out a
  new one; drop the old one afterwards.
- `router` refuses a request whose signature header is missing or malformed
  with `401` before reading its body, so an unsigned request cannot make the
  server buffer up to the body limit.
- Meta's signature carries no timestamp: a captured body can be replayed.
  Dedup turns replays within 7 days into duplicates. Not logging bodies is
  what keeps them from being captured; mTLS narrows who can connect at all.
- The library logs sizes, digests and field names, never payload values.
  Do not log request bodies, the signature header, or `WebhookEvent`'s
  `Debug` (names, numbers, message text) yourself.
- In tests, `meta_whatsapp_rs::webhooks::sign(&secret, body)` produces the header
  value Meta would send.

## 7. Callback overrides

Precedence is phone number, then WABA, then the app's callback. Set one with
`waba(id).subscribe_app(Some(&CallbackOverride::new(url, token)))` or
`phone_number(id).set_webhook_override(&override_)`
(`clear_webhook_override()` removes it); Meta verifies the URL with the
token like the app's callback. Only some fields follow an override
(`messages`, calls, groups, coexistence sync, among others); template and
account webhooks always go to the app's callback, so that endpoint must
exist even when every merchant has an override.

## 8. Operational alerts

```rust
use meta_whatsapp_rs::adapters::sink::FnSink;
use meta_whatsapp_rs::webhooks::fields::{AccountUpdateEvent, TemplateStatusEvent};

let alerts = FnSink::new(|event: WebhookEvent| async move {
    match &event {
        WebhookEvent::TemplateStatusUpdated { update, .. }
            if matches!(update.event, TemplateStatusEvent::Rejected | TemplateStatusEvent::Paused | TemplateStatusEvent::Disabled) =>
        {
            tracing::warn!(template = %update.message_template_name, status = update.event.as_str(), "template needs attention");
        }
        WebhookEvent::AccountUpdated { waba_id, update, .. }
            if matches!(update.event, AccountUpdateEvent::AccountRestriction | AccountUpdateEvent::AccountViolation) =>
        {
            // `Option`: an update whose `waba_info` names no WABA has none.
            tracing::error!(waba = ?waba_id, "account restricted or in violation");
        }
        WebhookEvent::Unknown { field, .. } => tracing::warn!(%field, "field not typed by this meta-whatsapp-rs version"),
        WebhookEvent::Unparsed { .. } => tracing::error!("signed body that is not a webhook payload"),
        _ => {}
    }
    Ok(())
});
```

Add it to the `FanoutSink`. Also watch `TemplateQualityUpdated`
(`new_quality_score`), `TemplateCategoryUpdated` (a re-categorized
template is billed differently), `PhoneNumberQualityUpdated` and
`BusinessCapabilityUpdated` (messaging limits), and the rate of `Unknown`:
a rising count usually means Meta shipped a field worth typing.

## 9. Dead letters

A sink that knows an event will never go through (a value its database
refuses for good, a shape its code cannot handle) says so with
`SinkError::permanent(e)` (`SinkError::Permanent`). Every other error,
and every error a sink does not classify, stays transient: `500`, Meta
redelivers. With a dead-letter store, the handler writes a permanently
refused event there, marks its dedup claim done, and delivers the rest
of the batch:

```rust
use meta_whatsapp_rs::webhooks::DeadLetters;

let dead_letters = DeadLetters::new(kv.clone()); // the same KvStore as the dedup guard is fine
let handler = WebhookHandler::builder(verifier, verify_token, sink)
    .dedup(DedupGuard::new(kv.clone()))
    .dead_letters(dead_letters.clone())
    .build();
```

- **Acknowledged only once written.** If the dead-letter write fails, the
  claim is released and the handler answers `500`: the event is never
  dropped silently. Without a store, a permanent error answers `500`
  like any other.
- **Keep the dedup guard.** A redelivery of the same body (after another
  of its events failed transiently) is then a duplicate; without it, the
  event is dead-lettered again.
- **Alert** on the `tracing::error!` "webhook event dead-lettered" (the
  letter's id, the event's kind and the business number; never the
  content or the sink's error text) or on `DeliveryReport::dead_lettered`.
- **Bounds.** 1000 letters (`with_capacity`; the oldest is overwritten,
  with a warning), 14 days per letter (`with_max_age`), 256 KiB per stored
  event (`with_max_event_bytes`; a larger one is kept without its content
  and cannot be replayed).
- **Replay** once the sink is fixed: `dead_letters.replay(id, &sink)` or
  `replay_all(&sink)`. It goes past the dedup guard; delivered, the letter
  is removed; refused permanently again, it stays with one more attempt.
  Two replays at once may both deliver: keep the sink idempotent.
  `list()` and `get(id)` read the letters; `remove(id)` deletes one.
- **Personal data.** A letter holds the event (a customer's message,
  their phone number) for up to the age bound: that is its retention.
  Erase a person's letters with the facade's eraser,
  `meta_whatsapp_rs::erasure::Eraser::new(conversations).with_dead_letters(dead_letters)`,
  whose `erase_all(&phone_number_id, &identities)` erases the
  conversation store and the letters together
  ([cms-inbox.md § 8](cms-inbox/erasure.md#8-erasing-a-customer-and-retention)).
  The letters keep their own index (`KvStore` has no scan), by business
  number and contact, under every identifier the event gives (BSUIDs,
  parent BSUIDs, phone numbers without `+`), so an erasure that knows
  the person by one of them reaches the letter. A letter that names
  nobody (a body that is not JSON) is in no index: only the bounds
  remove it. A letter dead-lettered while an erasure runs may be indexed
  after the erasure read the index: erase again, as the erasure
  procedure's last step says. Do not replay while erasing: a replay
  hands the event back to your sink.
- **The sink's error text is stored** with the letter (up to 512 bytes)
  and returned by `get` and `list`: if your error quotes the value it
  refused, it holds personal data too (erased with the letter, never
  logged by the alert).
- **Fan-out.** `FanoutSink` returns a transient error before a permanent
  one: a batch is dead-lettered only when every failing sink refused it
  for good.

## Not handled

`message_echoes` and `consumer_profile` (no documented payloads) arrive as
`Unknown`; so does a `standby` value with no message, echo or status. The
Thread control API (`pass`, `release`, `take`) is not wrapped. There is no API to fetch past
webhooks: what your sink did not persist is gone after Meta's 7 days.
