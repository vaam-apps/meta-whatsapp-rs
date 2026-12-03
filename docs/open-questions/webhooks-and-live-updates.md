# Open questions: Webhooks and live updates

Part of [Open questions](../../OPEN_QUESTIONS.md). The other sections are on
the other parts.

## Webhooks and live updates

Found by the security review of 8ee6fab.

30. **One permanent sink error fails the whole delivery.** When a sink
    fails, `WebhookHandler` answers 500 and Meta redelivers the whole POST
    (every event in it, possibly for several WABAs) for up to 7 days, then
    drops it. An event a sink fails on every time therefore holds back the
    events after it in the same body until all are lost. (The inbox's
    most likely case, U+0000 in a customer's message on Postgres, no
    longer fails: message content keeps it since the owner decided the
    former #18; a NUL in a Meta-assigned id, or any other permanent sink
    failure, still does this.) A dead-letter
    design would classify sink errors as transient or permanent,
    acknowledge a permanent one after writing the event (raw, size-bounded)
    to a dead-letter store with an alert and a replay path, and deliver the
    rest of the batch. Today the whole batch fails and Meta retries it.

    **Decided 2026-09-26 (coordinator, owner's delegation):** dead-letter.
    A sink error is classified transient or permanent; a permanent one
    writes the event (raw, size-bounded) to a dead-letter typed store on
    `KvStore`, raises an alert metric and keeps a replay path, and the
    rest of the batch is delivered and acknowledged; a transient one
    answers `500` as today. The delivery is acknowledged only after the
    dead-letter write succeeds, so nothing is dropped silently. An error
    a sink does not classify stays transient, so a sink that never opts
    in keeps today's behaviour. The raw events are personal data: the
    dead-letter store is bounded by count and age, and keeps its own
    per-contact index and an `erase`, which a facade-level eraser calls
    beside the conversation store's (`KvStore` has no scan, so L5's
    `ConversationStore::erase_all` cannot reach it by itself; reworded on
    2026-09-26 after L5's privacy review, which found that "L5's erasure
    reaches it" could not hold). Swappable: the sink classifies its own
    errors, and the store is a typed store like the others. Roadmap
    L21a.

    **Confirmed 2026-11-01 (coordinator, owner's delegation; roadmap
    L21a landed):** a sink signals with `SinkError::Permanent`
    (`SinkError::permanent`, `is_permanent`; a variant of core's existing
    leaf, additive, the enum `#[non_exhaustive]`), and `FanoutSink` is
    permanent only when every failing sink was. The handler acknowledges
    a permanent error only after `DeadLetters::record` wrote the event and
    indexed it (a failed write or index releases the claim and answers
    `500`), then marks its dedup claim done; replay goes past the guard
    (at least once). The event is stored in its serialized form, the one
    replay reads back (the body itself for an unparsed one), rather than
    the raw body. Bounds: 1000 letters (a ring, the oldest overwritten),
    14 days, 256 KiB per stored event (a larger one kept without its
    content, still indexed). The contact index takes every identifier the
    event gives (BSUIDs, parent BSUIDs, phone numbers), keyed by business
    number and contact; an event naming no number is erased by any
    number's erasure of the contact (over-deleting diagnostic copies is
    the safe direction for an erasure). The facade's erasure is a new
    `meta_whatsapp_rs::erasure::Eraser` rather than a change to
    `Inbox::erase_all` (whose rustdoc says it does not reach the
    letters). Swappable: the bounds are settings (`with_capacity`,
    `with_max_age`, `with_max_event_bytes`), the store is opt-in
    (`WebhookHandlerBuilder::dead_letters`), and which errors are
    permanent is each sink's choice. The namespaces `wa.webhook.deadletter`
    and `wa.webhook.deadletter.contact`, their keys' derivations and their
    records' shapes stay the owner's to confirm before the first release
    (roadmap § Owner touchpoints). Roadmap L21a.
