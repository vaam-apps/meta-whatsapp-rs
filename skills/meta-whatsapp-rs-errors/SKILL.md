---
name: meta-whatsapp-rs-errors
description: "Handling meta-whatsapp-rs errors correctly - the Error tree (Api, Http, Transport, Decode, Validation, Step, ...), classifying failures with err.kind() and ErrorKind instead of message text, what each Graph error code means (131047 window closed, 131050 opted out, 131049 per-user limit, 131062 BSUID refused, 133016 registration lock, ...), why a failed send is never replayed after a timeout or 5xx, and how a job queue decides between resend, never and reconcile. Load when writing a match on a meta-whatsapp-rs error, a retry or job queue around sends, or when an error code from Meta needs interpreting."
---

# meta-whatsapp-rs-errors

> **Verified against meta-whatsapp-rs df598e6647242d4f471579d7f84df12c3032c651 (2026-10-27).** On another revision, trust the code over this page.

Reference code: [examples/handle.rs](examples/handle.rs), compiled and
tested by meta-whatsapp-rs's own gate. Every code, its `ErrorKind` and what to do:
[references/error-kinds.md](references/error-kinds.md).

## When to use

Whenever code matches on a `meta_whatsapp_rs::Error`, retries anything, or runs a job
queue that sends messages.

## The tree

Every fallible call returns `meta_whatsapp_rs::Result<T>` = `Result<T, meta_whatsapp_rs::Error>`:

```text
Error::Api(GraphApiError)   Meta's error object; .kind() classifies .code
Error::Http { status, .. }  a non-Graph error body (an HTML 502)
Error::Transport(..)        no answer: timeout, connect, integrity (media hash)
Error::Decode { .. }        a 2xx body of an unexpected shape
Error::Validation(v)        refused locally, NOTHING was sent; v.field is the JSON path
Error::Webhook / Storage / Sink / Crypto / Config
Error::Credit(CreditError)  Solution Partner credit line: refused, busy, reconcile, revocation part-way
Error::Step { step, source } a multi-step flow (onboarding) stopped at `step`
Error::Other(anyhow)        your code, Typst's RenderError
```

`err.graph()` returns the `GraphApiError`, also through `Step`; its `code`
tells apart codes that share a kind. `ErrorKind` is `#[non_exhaustive]`:
keep a `_` arm. `ErrorKind::as_str` is the kind's stable `snake_case`
name (`template_not_found`), for your own error codes, logs and metrics
labels: never parse `Debug` output. `ErrorKind::ALL` lists every kind:
iterate it in a test of your own mapping, so a kind a new release adds
fails the test instead of landing in the `_` arm unseen.
`err.credit()` returns the `CreditError` of a Solution
Partner credit step the same way: each variant decides `is_retryable()`
and `may_have_been_sent()` itself (`Busy` is retryable; `Reconcile` and a
revocation that sent `DELETE`s may have been sent), and
`CreditError::revocation()` gives an incomplete revocation's report
(`meta-whatsapp-rs-embedded-signup`). `Reconcile`, and a revocation left with records
naming no business, are `ErrorKind::Unknown`: a person has to look.

## Branch on the kind

```rust
let template = TemplateMessage::new("order_shipped", "en_US").body([Parameter::text(order_no)]);
let msg = OutboundMessage::template(to, template).callback_data(format!("order:{order_no}")); // echoed on status webhooks
match messages.send(&msg).await {
    Ok(sent) => sent
        .message_id()
        .cloned()
        .map_or(Next::Reconcile, Next::Accepted),
    Err(Error::Validation(v)) => Next::FixInput(v.field),
    Err(e) => match e.kind() {
        ErrorKind::TemplateNotFound | ErrorKind::TemplateParameterMismatch => Next::FixTemplate,
        ErrorKind::MarketingOptedOut | ErrorKind::EcosystemEngagementLimit => {
            Next::StopMarketing
        }
        _ if !e.may_have_been_sent() => Next::Rejected(e),
        _ => Next::Reconcile,
    },
}
```

`Error::may_have_been_sent()` is the line between the two: `false` for a
Graph error on a 4xx response, a throttling error on any status, a local
validation or configuration error, or a connection that never opened —
nothing went out, fix and resend. `true` for a timeout, any other 5xx or
non-4xx status, an unreadable 2xx or anything unknown — the message may be
on its way; reconcile before resending. The OTP service keeps a code
verifiable by the same rule. ~~A throttling error on a 5xx is `true`~~:
until da39cf0; `false` now, as the retry policy assumed. ~~A Graph error
on a 1xx–3xx is `false`~~: until 8238853 (2026-09-24).

## Retries: "could succeed later" is not "safe to repeat"

- `err.is_retryable()` answers *could the same request succeed later*.
- The client retries **idempotent** requests (GET, DELETE, POSTs that set
  a value) on any retryable error, with jittered backoff
  (`RetryPolicy::default()`; `RetryPolicy::NONE` turns it off).
- A **send** (`Messages::send`, `Marketing::send`, uploads) is replayed
  only when `Error::may_resend()` holds: the error proves Meta did
  nothing (`RateLimited` or `PairRateLimited` on any status, the
  Business Use Case limits 80008, 80009 and 80014 excepted, an HTTP 429,
  or `131057`, the account in maintenance, on a 4xx). It is the
  library's one rule for a resend no one checks: the bot's paced
  broadcast follows it too. **A timeout or a 5xx on a send is returned,
  never replayed** (a throttling code excepted, on any status), nor is a
  `131000` on a 400: a duplicate OTP or order confirmation is worse than
  an error. The example's tests prove both behaviours.
- From a job queue, follow the same rule: resend later exactly what
  `e.may_resend()` allows. Anything else that could succeed later (a
  timeout, a `131000` on a 400, a template still syncing) is reconciled
  with status webhooks first (match `biz_opaque_callback_data`, see
  `meta-whatsapp-rs-webhook-events`):

```rust
pub fn after_failed_send(e: &Error) -> Resend {
    if e.may_resend() {
        return Resend::Later; // the library's one rule for a blind resend
    }
    if e.may_have_been_sent() || e.is_retryable() {
        return Resend::ReconcileFirst; // may be out, or a 131000 on a 400: check first
    }
    Resend::Never // a local refusal too; includes 131049, 131050 and 131048
}
```

## Pitfalls

- **Never match on message text or HTTP status**: Meta changes wording;
  the code is the contract.
- `Error::Decode` from `Messages::send` means Meta answered 2xx: treat the
  message as sent. Its snippet is withheld (the response names the
  recipient); only the error category and position remain. A list
  read's `Error::Decode`, and an `Error::Http` whose body names `paging`
  or `access_token`, withhold theirs too (Meta's paging links can embed
  the token): debug a list call from its request, not the snippet.
- A free-form send outside the window can also be accepted (`Ok`) and
  fail later, in its `failed` status webhook: `GraphApiError::kind`
  classifies `Status::errors` the same way.
- The inbox's local 24-hour refusal is `Error::Validation` whose kind is
  `ErrorKind::CustomerServiceWindowClosed`, the same as Meta's 131047.
  Branch on the kind, or on `ValidationError::is_customer_service_window_closed()`
  to tell the local refusal apart — not on `v.field`. Its ownership refusal
  (another app owns the thread) has a kind of its own,
  `ErrorKind::ThreadOwnedElsewhere` (`ValidationError::is_thread_owned_elsewhere()`).
- `EcosystemEngagementLimit` (131049) and `SpamRateLimited` (131048) are
  not retryable on purpose; `Registration` includes 133016 (a 72-hour
  lock), which is never retried.
- The same `GraphApiError` arrives in webhooks: `Status::errors` of a
  failed status, `InboundMessage::errors`, `WebhookEvent::ErrorReported`.
  An opt-out can show up there instead of on the send.
- Every public `validate()` returns `Result<(), ValidationError>`; `?`
  lifts it into `meta_whatsapp_rs::Error`. `OtpService::new` reports a bad config as
  `Error::Config`.

## What meta-whatsapp-rs does not do

- No retry scheduler, outbox or dead-letter queue for sends: a job queue
  on top is yours, and it must be idempotent (tag sends with
  `callback_data`).
- Webhook sink errors fail the whole batch, except `SinkError::Permanent`
  with a dead-letter store, which keeps that event and delivers the rest
  ([OPEN_QUESTIONS.md #30](https://github.com/vaam-apps/meta-whatsapp-rs/blob/main/docs/open-questions/webhooks-and-live-updates.md#webhooks-and-live-updates),
  roadmap L21a).

## Related skills

`meta-whatsapp-rs-send-messages`, `meta-whatsapp-rs-send-templates`, `meta-whatsapp-rs-marketing` (opt-outs),
`meta-whatsapp-rs-webhook-events` (errors in status webhooks), `meta-whatsapp-rs-embedded-signup`
(`Error::Step`), `meta-whatsapp-rs-testing` (scripting errors).
