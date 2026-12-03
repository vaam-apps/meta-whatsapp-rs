# Open questions: CMS inbox

Part of [Open questions](../../OPEN_QUESTIONS.md). The other sections are on
the other parts.

## CMS inbox

Found while writing the integrator guides and checking them against
7940d15 (32, 33).

32. **A call reopens the window, the inbox cannot see it.** Meta starts or
    refreshes the 24-hour customer service window when the customer
    messages the business number, *calls* it (answered or not), or accepts
    the business's call (`calling/pricing`). `InboxSink` records messages
    only, and `Inbox::window` is computed from the last recorded inbound
    message. So after a call, `Inbox::reply` (and `Inbox::send` without a
    template or a Direct Send category) refuses locally a free-form reply
    that Meta would accept.
    Options: record calls (`CallUpdated` / `CallStatusUpdated`) as window
    events in the `ConversationStore` (a port change), let the caller
    override the check, or keep it and document the template fallback (what
    the guides and skills do today).

    **Decided 2026-09-26 (coordinator, owner's delegation):** record the
    calls that reopen the window (`calling/pricing`: a customer's call,
    answered or not, and the customer accepting the business's call;
    `CallUpdated`, `CallStatusUpdated`) as window events in
    `ConversationStore`, a port change that is part of L5, and let the
    caller override the local check explicitly. Meta enforces the window
    either way; the local check only saves a request Meta would refuse.
    Swappable by the override (`ReplyChecks::window(false)`), and by
    recording calls yourself (`RecordingSwitches::ALL.calls(false)`).
    Roadmap L5 (the port) and L7 (the inbox), both landed; which call
    webhooks count is in docs/guides/cms-inbox.md § 5. The entry stays
    until nothing cites it (the header's rule).

33. **Message ids are unique per store, not per business number.** The
    Postgres `messages.id` is the table's primary key on its own (and the
    memory store keys by id alone; the SQLite and Redis stores of roadmap
    L8 key a message by `(phone_number_id, id)` and keep the rule with a
    separate index on the id, which the other answer would drop:
    `conversation_conformance::ids_are_stored_once_per_store`). If the
    same message id is ever
    delivered on two of an integrator's business numbers (for example a
    group both numbers are in, or one of its numbers writing to another,
    should Meta use one id on both sides), it is stored once, under the
    conversation that recorded it first: the second `append` returns
    `false` and changes nothing, and since `update_status` is scoped to the
    number (4b47bf7), the second number's statuses find no row either.
    Options: key messages by `(phone_number_id, id)` (a migration of the
    primary key; history cursors are already per conversation), or keep it
    and document it (what the guides and skills do today).

    **Left open on 2026-09-26:** the alternative to today's behaviour is
    keying stored messages by `(phone_number_id, id)`, a primary-key
    migration of stored data, which the owner's delegation leaves to the
    owner. Today's behaviour stays, documented as above. The roadmap's
    items that touch message ids (L5's lookup, L8's adapters) work with
    either answer.

<!-- 44 follows 33 in this section: a list of its own. -->

44. **Conversation Routing and the inbox.** Under Conversation Routing
    (`conversation-routing/*`) one responder owns a thread; the others may
    receive standby copies. `InboxSink` drops `StandbyObserved` and
    `ThreadControlChanged` (they arrive typed since the webhook
    conformance sweep), so: a merchant that observed a thread in standby
    and then gets `control_passed` has no recorded inbound message, and
    `Inbox::window` refuses a free-form reply Meta would accept; and the
    inbox does not know ownership, so after `control_taken` it still lets
    a reply through (Meta rejects Service sends from a non-owner). Options:
    record standby inbound messages as window events (not as unread
    messages), track ownership in the `ConversationStore` from the
    handovers, the `messages`/`standby` split, `release` and the 24-hour
    idle timeout (`conversation-routing/thread-control` § Tracking
    ownership), or keep it and document it (what the guides and skills do
    today).

    **Decided 2026-09-26 (coordinator, owner's delegation):** record
    standby inbound messages as window events (never as unread messages),
    and track thread ownership in `ConversationStore` from the handovers,
    `release` and the 24-hour idle timeout; the inbox refuses a reply
    locally when another app owns the thread, and the caller can override.
    It lands with L5 and #32, so adapters change once, and the service
    makes the two event types tenant-visible in M2d (design D25).
    Swappable by the override: ownership is advisory, Meta enforces it.
    Roadmap L5 (the port), L7 (the inbox) and M2d.
    Amended 2026-09-27 (coordinator, owner's delegation), with L7's
    review: after a handover to this app (a stored `control_passed`)
    newer than the last inbound message
    recorded for the conversation, the local window check treats the
    window as unknown and lets Meta decide, until the next inbound
    message or 24 hours after the handover, whichever comes first. An
    app that receives handovers without standby copies never saw the
    customer's messages to the previous owner
    (`conversation-routing/conversation-context`), and a thread is passed
    only while active (`conversation-routing/thread-control`, idle after
    24 hours: `thread-lifecycle`); losing a reply the customer is waiting
    for is worse than an occasional 131047 from Meta. The store keeps no
    source for an ownership record, so the code also trusts this app's
    own `Inbox::record_thread_owner(.., ThreadOwner::ThisApp, ..)` after
    a `take`, which Meta does not restrict to an active thread (after a
    take of an idle thread the reply meets Meta's 131047). Accepted as
    part of this decision (same day, coordinator): both cases err towards
    letting Meta decide, and the same switch turns both off; telling them
    apart needs a source on `ThreadOwnership`, a port change that would
    buy only a local refusal Meta makes anyway. Swappable by
    `ReplyChecks::trust_handover(false)` (an app with standby copies) or
    `ReplyChecks::window(false)`; the ownership refusal is its own
    `ErrorKind::ThreadOwnedElsewhere`, each recording a switch
    (`InboxSink::with_recording`) and the idle timeout a setting
    (`Inbox::with_thread_idle_after`). Roadmap L7 and M2d (both landed:
    the service's tenants receive the two event types the inbox records
    from, on M2a's routes the same checks).
