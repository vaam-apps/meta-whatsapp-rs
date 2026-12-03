# The error tree

Part of [meta-whatsapp-rs architecture](architecture.md).

## Error tree

`meta_whatsapp_core::Error` is the root; every public fallible function returns
`meta_whatsapp_core::Result<T>`. See `crates/meta-whatsapp-core/src/error/mod.rs` for the tree.

- Every public fallible function returns `meta_whatsapp_core::Result<T>`, with one
  exception: pure, I/O-free functions (signature/token verification,
  Flows endpoint crypto, Typst rendering, and every public `validate()`)
  may return their precise error (`CryptoError`, `WebhookError`,
  `meta_whatsapp_typst::RenderError`, `Result<(), ValidationError>`); `?` lifts them
  into `meta_whatsapp_core::Error`.
- `thiserror` for every typed node. `anyhow::Error` only as the opaque leaf
  for failures raised by code we do not own (adapters, integrators):
  `TransportError::{Connect, Backend}`, `StorageError::Backend`,
  `SinkError::Delivery`, `Error::Other`.
- Branch on `Error::kind()` → `ErrorKind` (classified from Graph error
  `code`, per Meta's guidance) and `Error::is_retryable()`. Never on message
  text, HTTP status, or subcode. A `ValidationError` is `InvalidParameter`
  (fix the input), except the inbox's two local refusals of a state that
  must change first, each with a field constant, a constructor, a
  predicate and a kind of its own: the closed window
  (`ValidationError::customer_service_window_closed()`) is
  `CustomerServiceWindowClosed`, like Meta's `131047`, so one condition has
  one kind; a thread another app owns under Conversation Routing
  (`ValidationError::thread_owned_elsewhere()`) is `ThreadOwnedElsewhere`,
  like Meta's `131070` (a service message without owning the thread,
  `conversation-routing/thread-control` § Errors). `Error::kind` looks
  through `Step`, and so does
  `meta_whatsapp_rs::inbox::is_thread_owned_elsewhere`. The service answers
  both `409`.
- Two questions about a failed send, two methods.
  `Error::may_have_been_sent` says whether it may have reached Meta
  (`false`: fix and resend; `true`: reconcile with the status webhooks
  first). `Error::may_resend` is the one rule for resending it
  *automatically*, with no person or reconciliation in between, and it
  is conservative: only an error that proves Meta refused the request
  before doing anything (a throttling code on any status, the Business
  Use Case limits `80008`, `80009` and `80014` excepted, an HTTP 429,
  `131057` on a 4xx). The client's `RetryPolicy` (for a request that is
  not idempotent) and the bot's broadcast both follow it, and a policy of
  theirs can only be stricter. A `131000` on a 400 is not resent
  automatically, although `may_have_been_sent` is `false`.
- Multi-step flows (Embedded Signup onboarding) wrap failures with
  `Error::in_step("stable_step_name")` so callers know how far they got.
- **`Error::Credit(CreditError)`**, the first leaf added for a feature
  module, and why: a Solution Partner credit line is money (the partner
  pays for every message on a shared line, and an attached line cannot be
  taken back), and its steps stop in ways no existing leaf describes. A
  `ValidationError` is never retryable and never sent, but a busy credit
  step is worth retrying, a share that raced a revocation did reach Meta,
  and a revocation that stopped part-way has already sent `DELETE`s and
  carries a report the caller must act on. `CreditError` decides
  `is_retryable` and `may_have_been_sent` per variant: `Busy` (retryable;
  `posted` only for the two-call method's recorded share), `Revoked`
  (`posted` when a share raced a revocation and was revoked at once, or
  is recorded for the next revocation), `OwnerUnknown`, `StatusUnknown`
  and `ApprovalRequired` (nothing sent, not retryable), `Reconcile` (sent,
  not retryable: a share may be live, its answer lost or not found by a
  racing revocation; a person checks Meta Business Suite), `AttachFailed`
  (the two-call method's share went out, its attach did not; retryable
  and kind as the attach's error) and `RevocationIncomplete`, whose
  `RevocationIncomplete` struct holds the `CreditRevocation` report, the
  `failed`, `unconfirmed` and `unattributed` records, `share_pending` (a
  share with no recorded outcome the call revoked nothing for),
  `deletes_sent`, a ledger failure as `ledger` and the first failure on
  Meta's side as its `source`; it is retryable unless a record names no
  business or the source is not (a ledger failure never makes it
  unretryable: a repeat writes the ledger again). `CreditError::kind()`
  is `ServiceUnavailable` for `Busy` and for an incomplete revocation
  that only a later call can finish, `Unknown` for the states only a
  person can settle (`Reconcile`, records naming no business), the
  source's kind for an incomplete revocation with one, and
  `InvalidParameter` for the refusals. Helpers:
  `Error::credit()` (looks through `Step`, like `graph()`),
  `CreditError::revocation()`, and `EmbeddedSignup::is_credit_line_revoked`
  / `is_credit_step_busy`.
- **`SinkError::Permanent(anyhow::Error)`**, the one variant added to
  an existing leaf for dead-lettering (roadmap L21a, `OPEN_QUESTIONS.md`
  #30), and why: only the sink knows whether an event can ever be
  accepted (a value its database refuses forever, a shape its code cannot
  handle), and the webhook handler must tell that from "try again later"
  without knowing the sink's error types. `SinkError::permanent(e)`
  builds it, `SinkError::is_permanent` asks; every other variant is
  transient, so a sink that never classifies keeps today's behaviour
  (`500`, Meta redelivers the batch). Not an `ErrorKind` (those classify
  Graph codes) and not a method on `Error` (the handler sees the
  `SinkError` before it becomes one). `is_retryable` and
  `may_have_been_sent` are `false`, like every sink error. `FanoutSink`
  returns a transient error before a permanent one, so a fan-out is
  permanent only when every failing sink was.
- **`Error::Conversion(ConversionError)`**, the second leaf added for a
  feature, and why: a `media::MediaConverter` (roadmap L19) fails in ways
  that are not input errors alone. A converter that is not installed
  (`BinaryMissing`) or lacks an encoder (`EncoderMissing`) is the
  deployment's to fix (`FeatureNotAvailable`); a run past its time limit
  (`Timeout`, `ServiceUnavailable`) is the one worth retrying; an input
  it cannot read (`InputRejected`) is `InvalidParameter`; an output of
  the wrong format (`OutputInvalid`) or a process killed (`Killed`) is
  `Unknown`. A `ValidationError` would make the first two the caller's
  fault and the timeout final; a `TransportError::Timeout` would say a
  conversion may have reached Meta. None of them was sent:
  `may_have_been_sent` is `false` for every variant. An empty input, or
  one too large before or after conversion, stays a `ValidationError` on
  `input`. A missing binary is this node, not a `ConfigError`, so that a
  caller handles every converter failure in one place. It adds no
  `ErrorKind`, so the service's error codes are unchanged (its
  `classify` answers it `422 invalid_request` on `file` for an input the converter refuses and `502 media_conversion_failed` otherwise, since M5c1). Helper:
  `Error::conversion()` (looks through `Step`).
- Examples and binaries use `anyhow::Result` at the edge.
- No module adds a variant to the root for its own convenience; a new leaf
  needs a reason in this document.
