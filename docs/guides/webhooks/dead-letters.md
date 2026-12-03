# Webhooks: keep what failed

Part of [Webhooks](../webhooks.md).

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
  ([cms-inbox.md § 8](../cms-inbox/erasure.md#8-erasing-a-customer-and-retention)).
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
