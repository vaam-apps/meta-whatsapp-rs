# CMS inbox: the window, receipts and live updates

Part of [CMS inbox: merchants chat with their customers](../cms-inbox.md).

## 5. The 24-hour window in the UI

Free-form replies are accepted only within 24 hours of the customer's last
message. Show the state before the merchant types: `inbox.check_reply(&key)`
decides as `reply` will, and `inbox.window(&key)` gives the times.

| `inbox.check_reply(&key)` | Show |
| --- | --- |
| `Ok(())`, with `inbox.window(&key).closes_at()` in the future | the composer, and "reply window closes in 3 h" |
| `Ok(())`, the recorded window closed or never opened (a handover to your app the window check trusts, [below](routing.md#conversation-routing-who-owns-the-thread)) | the composer; Meta decides (131047 if its window is closed too) |
| `CustomerServiceWindowClosed` | no free text: a picker of approved templates (also when no inbound message was ever recorded: `closes_at()` is `None`) |
| `ThreadOwnedElsewhere` | "handled by another app": templates only |

```rust
use meta_whatsapp_rs::client::messages::Text;

// `reply`'s own checks, clock and ReplyChecks, without sending.
let content: MessageContent = match inbox.check_reply(&key).await {
    Ok(()) => Text::new(body).into(),
    Err(e) if e.kind() == ErrorKind::CustomerServiceWindowClosed => {
        TemplateMessage::new("follow_up", "en_US").into() // a template the merchant chose
    }
    Err(e) => return Err(e), // ThreadOwnedElsewhere (below), or storage
};
match inbox.reply(&key, content).await {
    Ok(sent) => push_to_ui(sent.message_id()), // your own replies are not broadcast
    Err(e) if e.kind() == ErrorKind::CustomerServiceWindowClosed => show_template_picker(),
    Err(e) => return Err(e),
}
```

`inbox.window_is_open(&key)` is the window alone (`inbox.window(&key)`
at the inbox's clock); `check_reply` is what `reply` will decide.

- `reply` refuses free text outside the window **before** any request
  (`Error::Validation` on field `customer_service_window`, whose `kind()` is
  `CustomerServiceWindowClosed`, like Meta's own 131047): one branch covers
  both. Templates are exempt, and so are Direct Send `utility` and
  `authentication` messages (Meta sends them as templates); a Direct Send
  `service` message is not: Meta drops it outside the window
  (`direct-send/send-utility-and-authentication-messages`).
- Meta also opens the window when the customer **calls** you, answered or
  not, and when they accept your call (`calling/pricing`). `InboxSink`
  records these as *window events*, never as messages (no history row, no
  unread count), and `inbox.window(&key)` opens from the latest of the
  customer's last message and the latest window event
  ([open question](../../open-questions/cms-inbox.md#cms-inbox) 32). Which call
  webhooks count: a `USER_INITIATED` `connect`, `call_created` (SIP) or
  `terminate`; a call status `ACCEPTED`; a `BUSINESS_INITIATED`
  `terminate` with a `start_time` (the call was picked up). Not a
  `RINGING` or `REJECTED` status, not your own call's `connect` (sent
  before the customer answers), and not an event without a `direction`.
  A `terminate` that arrives before its `connect` dates the call at its
  `start_time`, or at the end of an unanswered call: the local window can
  then close up to the ringing time later than Meta's.
- A customer's message that reached another responder under Conversation
  Routing (a standby copy) is a window event too
  ([below](routing.md#conversation-routing-who-owns-the-thread)).
- Meta notes that, rarely, a reply inside the window is refused anyway.
  Keep the template fallback reachable.
- Templates must be approved in the merchant's WABA, in that language;
  list them with `client.with_token(t).templates(waba_id).list(…)`.
- `reply` addresses the contact itself (a BSUID as `recipient`, a `wa_id` as
  `+<digits>`). For a quoted reply or callback data, build the message with
  `inbox.recipient(&key)` and call `inbox.send(&key, msg)`; a message
  addressed to anyone else is refused.
- After a successful send the outbound row is stored as `Accepted`; status
  webhooks move it to `Sent`, `Delivered`, `Read` (never backwards). If that
  store write fails it is logged, not returned: never retry a `reply` that
  returned `Ok`, and treat a timeout as "may have been sent".
- Both local checks only save a request Meta would refuse: Meta enforces
  the window (131047) and thread ownership itself. `ReplyChecks` turns
  either off, per inbox: `inbox.with_reply_checks(ReplyChecks::ALL.window(false))`
  lets Meta decide on the window, `ReplyChecks::NONE` turns every check
  off; for one call, use a clone (an `Inbox` is cheap to clone).
- After a handover to your app (a `control_passed`), the window check
  trusts it: see [below](routing.md#conversation-routing-who-owns-the-thread).

## 6. Read receipts and typing

`inbox.mark_read(&key)` only resets your unread counter. The customer's
blue ticks and the typing bubble are Meta calls, with the id of the latest
inbound message:

```rust
let messages = client.with_token(stored.token).messages(number);
messages.mark_read(&latest_inbound_id).await?; // also marks earlier ones; within 30 days of receipt
messages.mark_read_with_typing_indicator(&latest_inbound_id).await?; // only if a reply follows
```

The typing indicator disappears after 25 seconds or at the reply. It is not
replayed on errors: a late retry would show "typing…" after the answer.

## 7. Live updates over SSE

```rust
// in the authenticated GET /inbox/{number}/events handler, after inbox_for(...)
let number = inbox.phone_number_id().clone();
let only_this_number = move |e: &WebhookEvent| e.phone_number_id() == Some(&number);
meta_whatsapp_rs::webhooks::sse(live.subscribe(), only_this_number) // impl IntoResponse
```

```js
const events = new EventSource(`/inbox/${numberId}/events`, { withCredentials: true });
events.addEventListener('whatsapp', (e) => render(JSON.parse(e.data))); // {"event": "message_received", ...}
events.addEventListener('lagged', () => reloadHistory()); // the browser fell behind
```

- The filter must be an **allow-list**. `Unknown` and `Unparsed` events have
  no phone number id and carry raw bodies of any tenant: a filter such as
  `e.phone_number_id().is_none_or(…)` leaks them.
- Every open stream receives the same `Arc` of an event, not a copy
  (since roadmap L21b), so a multi-megabyte history sync is held once
  however many inboxes are open. Each stream still runs its filter on
  every merchant's events.
- The two sinks run concurrently: a live event can reach the browser before
  the store has it. Render the event itself; it carries the whole message.
- The broadcast channel lives in one process. With several instances, a
  webhook lands on one of them and browsers connected to the others see
  nothing live. Relay events between instances (Postgres `LISTEN/NOTIFY`,
  Redis pub/sub) into each instance's channel; meta-whatsapp-rs does not provide it.
