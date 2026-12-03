# How the webhooks crate works

Part of [meta-whatsapp-rs architecture](architecture.md).

## Webhooks (`meta-whatsapp-webhooks`)

```
POST body ─► verify X-Hub-Signature-256 (HMAC-SHA256, constant-time, any of N app secrets)
         ─► parse WebhookPayload{object, entry[{id, time?, changes[{field, value}]}]}
         ─► normalize into Vec<WebhookEvent> (one per message/status/change)
         ─► optional DedupGuard: lease a claim (pending, 60 s) → EventSink<WebhookEvent>
             → on SinkError::Permanent, with DeadLetters: write the dead letter, then go on
             → confirm (done, TTL 7 days + 1 h — Meta retries for 7) or release on sink error
```

Dedup is a **lease, not a marker**: a marker written before delivery would
swallow Meta's retry if the request died between marking and delivering
(timeout, crash, deploy), losing the event for 7 days. A retry that finds a
live lease gets `WebhookError::ClaimInFlight` (answered `503`, Meta retries
later). Every claim transition is a version-checked `compare_and_swap`, so an
expired lease can't overwrite a newer claim. Dedup keys are hashed before
they reach the store (group status keys contain participants' phone numbers).
Logs carry sizes, digests and field names only — never payload values.

**Dead letters** (`deadletter::DeadLetters`, `WebhookHandlerBuilder::dead_letters`;
roadmap L21a). An event the sink refuses permanently
(`SinkError::Permanent`) is written to a typed store on `KvStore`, its
dedup claim marked done, and the rest of the batch delivered; the
delivery is acknowledged only after that write succeeded (a failed write
releases the claim and answers `500`). Transient and unclassified sink
errors answer `500` as before, and so does a permanent one without a
store. The store is bounded by count (a ring of `capacity` slots, 1000 by
default: letter `id` lives in slot `id % capacity`, so the oldest is
overwritten without a scan, with a warning), by age (each record's TTL,
14 days by default: the retention of the personal data an event holds)
and by size (an event over 256 KiB serialized is kept without its
content). Alert: a `tracing::error!` per letter (id, kind, business
number; never content or the sink's error text) and
`DeliveryReport::dead_lettered`. Replay (`replay(id, sink)`,
`replay_all(sink)`) hands the stored event to a sink past the dedup guard:
delivered, the letter goes; refused permanently again, it stays with one
more attempt. Erasure: `KvStore` has no scan, so the store keeps a
per-contact index (every identifier the event gives: BSUIDs, parent
BSUIDs, phone numbers without `+`; the business's own number left out)
keyed by business number and contact, and
`DeadLetters::erase(phone_number_id, contacts)`; the facade's
`erasure::Eraser` calls it beside `ConversationStore::erase_all`.

- `verify_subscription(query, &VerifyToken) -> Result<String /*challenge*/>`
  (constant-time token compare, `hub.mode == "subscribe"`).
- Typed values for every documented field (`messages` — all inbound types,
  statuses with pricing, errors; template status/quality/category/components
  updates; phone number name/quality; account update/review/alerts;
  business capability; security; user preferences (marketing opt-out);
  history, smb app state sync, smb message echoes (coexistence); partner
  solutions; payment configuration; calls; flows; groups;
  business_username_updates, user_id_update; Conversation Routing's
  messaging_handovers and standby, and the `conversation_context` summary
  on messages; the Marketing Messages API's `user_actions` click events).
  Every example payload on a page that prints a webhook body is a fixture,
  listed with its page in `tests/conformance/manifest.rs`, whose test
  checks the exact events, that every value survives the typed parse, that
  no value falls into a catch-all, and signed delivery through the handler
  (a fixture missing from the manifest fails it). Unknown fields and unknown
  message types parse into `Unknown { … raw: serde_json::Value }` — **a new
  Meta field must never fail a delivery**.
- `WebhookEvent` carries `waba_id`, `phone_number_id` (when the field has
  one), and the user identity (`wa_id?`, `user_id?` BSUID, `parent_user_id?`,
  `username?`). Standby copies (`StandbyObserved`) are a variant of their
  own, never a `MessageReceived`: a responder that only observes a thread
  must not answer it.
- A body that verifies but fails to parse is acknowledged (so Meta stops
  retrying for 7 days) and surfaced as `WebhookEvent::Unparsed{raw}` +
  a `tracing::error!` carrying only size and digest. A bad signature is
  rejected (401); blank app secrets and blank verify tokens fail closed
  (a blank app secret at `SignatureVerifier::new`; a blank verify token
  at each verification, and at startup when the caller runs
  `WebhookHandler::check`, since the builder stays infallible).
  Default body limit: 3 MiB (Meta: payloads up to 3 MB).
- `axum` feature: `router(handler)` with `GET` verify + `POST` receive
  (raw bytes, body limit), and an SSE helper that turns a broadcast
  subscription (filtered by phone number id) into `text/event-stream` for
  a live inbox. The `POST` route checks that `X-Hub-Signature-256` is
  present and well-formed (`sha256=` + 64 hex; no secret or body needed)
  before reading the body, so an unsigned request is a `401` without being
  buffered; `SIGNATURE_HEADER` is defined outside the `axum` feature for
  framework-free integrations. The SSE helper reads a
  `broadcast::Receiver<Arc<WebhookEvent>>`: every subscriber gets the
  same allocation of an event, never a copy of its own (roadmap L21b),
  and its filter runs on that shared event.
