# CMS inbox: who owns the thread

Part of [CMS inbox: merchants chat with their customers](../cms-inbox.md).

### Conversation Routing: who owns the thread

Under Conversation Routing (`conversation-routing/*`) one responder owns
a thread; the others may receive *standby* copies and must not answer.
No endpoint reports the owner, so `InboxSink` keeps it from Meta's
signals (`conversation-routing/thread-control`, "Tracking ownership"),
and `inbox.thread_owner(&key)` says who owns the thread now (`None`
when nothing was ever recorded: no routing):

| Signal | Recorded as |
| --- | --- |
| a handover `control_passed` (`ThreadControlChanged`) | `ThreadOwner::ThisApp`, with the new owner's role |
| a handover `control_taken` | `ThreadOwner::AnotherApp` (the escalation partner took it) |
| a standby copy of the customer's message (`StandbyObserved`) | `AnotherApp`, dated 1 ms before the copy so that it never overrides a handover of its second (in either order, and when two replicas race); and a window event, never a message |
| a message on `messages` after the record (one of a standby copy's second included) | `ThisApp` (derived when read; nothing is written per message). Not a customer's answer to a call permission request: it reaches the Incoming Call primary and the standby partners on `messages` and "does not change thread ownership" (`conversation-routing/calling-webhooks`) |
| your own `release` (no webhook) | call `inbox.record_release(&key)` once your `release` request succeeded: `Idle` |
| your own `pass`, or `take` as the escalation partner (Meta tells only the other side) | `inbox.record_thread_owner(&key, ThreadOwner::AnotherApp, Some(target_role))` after a pass, `ThreadOwner::ThisApp` with `escalation` after a take; when you hold the user as a `Recipient` and not the key, `inbox.record_thread_owner_of(&user, owner, role)` and `inbox.record_release_of(&user)` find the conversation the sink would record a handover under (`inbox.conversation_of(&user)`: a phone number linked to a BSUID leads to the BSUID) and date the record to the second, so a handover webhook of that second or later wins (the service's thread control routes do this, roadmap M5l2) |
| 24 hours without the customer (`Inbox::THREAD_IDLE_AFTER`; `Inbox::with_thread_idle_after` sets another) | `Idle` (derived when read) |

```rust
use meta_whatsapp_rs::inbox::{ReplyChecks, is_thread_owned_elsewhere};

match inbox.reply(&key, Text::new(body).into()).await {
    Ok(sent) => push_to_ui(sent.message_id()),
    // Nothing was sent: another app (the escalation partner, a Business
    // AI) answers this customer now. A template needs no ownership.
    Err(e) if is_thread_owned_elsewhere(&e) => show_handled_elsewhere(),
    Err(e) => return Err(e),
}
// The designated escalation partner's service message takes the thread:
// its inbox turns the ownership check off.
let escalation = inbox.with_reply_checks(ReplyChecks::ALL.thread_owner(false));
```

- A handover names the customer by `sender.phone_number` only (Meta may
  omit it: then nothing is recorded). `InboxSink` records it under the
  conversation that number leads to: along the identity links (a number
  whose messages carried a BSUID leads to that BSUID, and a BSUID change
  on to the new one), else to the BSUID of a synced address book contact
  with that number, else under the phone number itself. A phone number
  recycled by the operator can lead to its earlier owner's conversation:
  the check is advisory, and `ReplyChecks` turns it off. Mapping a
  handover reads the store while the webhook request waits: up to 16
  identity link reads (`inbox::MAX_LINK_STEPS`), then, when no link leads
  anywhere, one `identities` read and one `contact` read per identity.
  To map handovers your own way, switch them off
  (`RecordingSwitches::ALL.handovers(false)`) and call
  `ConversationStore::set_thread_owner` from your own sink
  (`inbox::handover_key` is the inbox's mapping, public).
- The refusal is `Error::Validation` on field `thread_owner`
  (`ValidationError::thread_owned_elsewhere()`), whose `kind()` is
  `ErrorKind::ThreadOwnedElsewhere`, a kind of its own, the same as
  Meta's `131070` (a service message from a responder that does not own
  the thread, idle threads included:
  `conversation-routing/thread-control` § Errors). Branch on the kind,
  or on `is_thread_owned_elsewhere` for the local refusal alone (it looks
  through `Error::Step`). An HTTP layer answers it like the window's
  refusal, `409` (the `cms_inbox` example does, and the service's code is
  `thread_owned_elsewhere`), not `422`: a state to change, not an input to
  fix. Templates and Direct Send `utility` and `authentication` messages
  need no ownership (`conversation-routing/thread-lifecycle`, "Sending
  without ownership").
- An idle thread is not refused: the customer's next message claims it.
  Meta refuses a service message on an idle thread too (except from the
  escalation partner); a thread idle after 24 hours without the
  customer is usually outside the window too, which the window check
  refuses.
- **A handover the window check trusts.** An app that receives
  handovers without standby copies (Meta then puts a
  `conversation_context` summary on the `control_passed` instead:
  `conversation-routing/conversation-context`) never saw the customer's
  messages to the previous owner, so its recorded window can read closed
  while Meta's is open: a thread is passed only while it is active
  (`conversation-routing/thread-control`; idle after 24 hours of
  inactivity, `thread-lifecycle`). So when the thread's stored owner
  record is this app (a `control_passed`, or `record_thread_owner`) and
  is newer than the customer's last inbound message recorded here, the
  window check treats the window as unknown and lets Meta decide: the
  reply goes out, until the customer's next message or 24 hours after
  the handover, whichever comes first. Losing a reply the customer is
  waiting for is worse than an occasional 131047 from Meta. The store
  keeps no source for the record, so your own
  `record_thread_owner(&key, ThreadOwner::ThisApp, …)` after a `take` is
  trusted the same way, although Meta does not say a take needs an
  active thread: after taking a thread you know is idle (the customer
  silent for 24 hours, so their window is closed too), send a template,
  or check that reply with the trust off. An app that
  does receive standby copies knows the window and may turn the trust
  off: `ReplyChecks::ALL.trust_handover(false)`. `inbox.window(&key)`
  and `window_is_open` still show the recorded window;
  `inbox.check_reply(&key)` shows the trust.
- An app that shares the number with a **Meta Business Agent and no
  routing configuration** receives standby copies, but its service
  message makes it the active handler
  (`conversation-routing/standby-partners`); nothing in the webhooks
  tells this setup apart, so turn the ownership check off in its inbox
  (`ReplyChecks::ALL.thread_owner(false)`).
- A pass by your own app is not reported to you (the new owner gets
  `control_passed`), nor a take (the previous owner gets
  `control_taken`): record them with `inbox.record_thread_owner` once
  your `ThreadControl::pass` or `ThreadControl::take`
  (`client.thread_control(number)`, roadmap L15) succeeded, and your
  `ThreadControl::release` with `inbox.record_release`.
- Standby echoes and receipts record nothing, and a group's standby copy
  records no owner (the routing pages describe threads with one
  customer).

The rules above that read what your app received can be wrong in a few
setups. Each is a documented choice with its swap:

| Rule | When it is wrong | Swap |
| --- | --- | --- |
| An idle thread is never refused, even right after `record_release` | Meta refuses a service message on an idle thread (except from the escalation partner) | read `inbox.thread_owner(&key)` yourself and offer a template when it is `ThreadOwner::Idle` |
| A call event without a `direction` records nothing | a customer's call whose webhooks all lack it (the user-initiated page's first `connect` example has none; its terminate has one) | `RecordingSwitches::ALL.calls(false)` and your own rule, starting from `inbox::call_window`, or `ReplyChecks::ALL.window(false)` |
| A `terminate` recorded before its `connect` dates the call at its `start_time`, or at the end of an unanswered call | the local window then closes up to the ringing time later than Meta's (Meta answers 131047 in that gap) | the same |
| A handover follows the identity links and synced contacts of a phone number | a number recycled by the operator can lead to its earlier owner's conversation | `RecordingSwitches::ALL.handovers(false)` and your own mapping, or `ReplyChecks::ALL.thread_owner(false)` |
| A standby copy means another app owns the thread | the Meta Business Agent setup above | `ReplyChecks::ALL.thread_owner(false)` |
| A thread goes idle 24 hours after the customer's last message | Meta changes the timeout | `Inbox::with_thread_idle_after` |
| A `ThisApp` record newer than the customer's last message lets Meta decide the window for 24 hours: a `control_passed`, and your own `record_thread_owner` too (the store keeps no source) | an app that receives standby copies (it knows the window); a take of an idle thread (Meta's window is closed: it answers 131047) | `ReplyChecks::ALL.trust_handover(false)` (for one call: a clone), or a template |
