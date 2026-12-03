---
name: error-tree
description: "How meta-whatsapp-rs errors are shaped — the meta_whatsapp_core::Error tree (thiserror nodes, anyhow opaque leaves), ErrorKind classification of Graph error codes, retry safety, in_step for multi-step flows. Use when handling, adding or classifying an error, or deciding whether something may be retried."
metadata:
  internal: true
---

# The error tree

```
Error ─ Api(GraphApiError) → .kind(): ErrorKind   (branch here)
      ─ Http{status, body_snippet}                non-Graph error body
      ─ Transport(TransportError)                 no response
      ─ Decode{context, source, body_snippet}
      ─ Validation(ValidationError{field, reason})
      ─ Webhook / Storage / Sink / Crypto / Config
      ─ Credit(CreditError)                       Solution Partner credit line: refused, busy,
                                                  reconcile, or a revocation part-way (with report)
      ─ Conversion(ConversionError)               a media converter failed: binary or encoder missing,
                                                  timeout (the one retryable), input rejected, bad output, killed;
                                                  never sent
      ─ Step{step, source}                        multi-step flow failed at `step`
      ─ Other(anyhow::Error)                      integrator code
```

## Rules

- **Classify by `code`** (Meta's guidance), in
  `crates/meta-whatsapp-core/src/error/graph.rs` `ErrorKind::from_code`. A new code →
  extend the match *and* the spot-check test; cite the doc row.
- **A new `ErrorKind` variant** goes before `Unknown` (which stays last).
  It goes into `ErrorKind::ALL`: the build fails otherwise, as a `const`
  assertion checks the list's length against `Unknown`'s position. It gets
  a new `snake_case` name in `ErrorKind::as_str` and a row in `PINNED_NAMES`.
  **Never change an existing name**, even when renaming a variant. The name
  is a stable error code that callers store and compare (an HTTP API's
  error code, metrics labels). Code that maps kinds iterates
  `ErrorKind::ALL` in its tests, so the new kind fails them until you
  decide it there too. The service's HTTP status table is one such place:
  `crates/meta-whatsapp-server-core/src/error.rs` (`kind_code` and `CODES`)
  and `crates/meta-whatsapp-server/tests/errors.rs`. That test reads the
  table of section 5.2 in `docs/guides/server/error-model.md`: add the code
  there too. The codes are a public contract (the OpenAPI document's
  `ErrorCode`): regenerate the document and commit it.
- `is_retryable()` = could succeed later. **Safe to resend automatically**
  is separate, and there is one rule for it: `Error::may_resend()` —
  a throttling kind (`ErrorKind::is_rejected_before_processing()`) on any
  status, except the Graph API's Business Use Case limits
  (`GraphApiError::BUSINESS_USE_CASE_LIMITS`: `80008` WhatsApp Business
  Management API, `80009` Catalog Management, `80014` Catalog Batch, from
  `graph-api/overview/rate-limiting` § Error Codes; `RateLimited`, so a
  GET retries, but Meta's wait is minutes and a send is not resent), an
  HTTP 429, or `131057` (account in maintenance) on a 4xx;
  it implies `!may_have_been_sent()`. The client's `RetryPolicy` (for a
  request that is not idempotent) and the bot's broadcast both call it,
  and a policy may only be stricter. Conservative on purpose: a `131000`
  on a 400, a transient 4xx or a connect error is not resent, though
  `may_have_been_sent()` is `false`. Widening it widens every automatic
  resend at once: pin each case in
  `may_resend_only_what_meta_provably_refused`. The client never replays
  a non-idempotent request on a timeout.
- Never retry `EcosystemEngagementLimit` (131049) or `SpamRateLimited`
  (131048) automatically: for 131049 Meta says a resend within 24 hours
  only gets another error; 131048 restricts the number, and Meta's advice
  is to check its quality status.
- `MarketingOptedOut` (131050): record the opt-out; never retry.
- `CustomerServiceWindowClosed` (131047): send a template instead.
- **A local refusal of a state Meta also refuses** stays a
  `ValidationError` (never retryable, never sent: both true of it) with a
  kind of its own, not `InvalidParameter`: a field constant, a
  constructor and a predicate on `ValidationError`, an arm in
  `Error::kind`, and a test in the style of
  `a_local_window_refusal_has_the_same_kind_as_131047`. The two today:
  `CUSTOMER_SERVICE_WINDOW` → `CustomerServiceWindowClosed` (Meta's
  131047 too) and `THREAD_OWNER` → `ThreadOwnedElsewhere` (Meta's
  131070 too, from `conversation-routing/thread-control` § Errors). Both
  are in the service test's `local_refusals` list
  (`crates/meta-whatsapp-server/tests/errors.rs`), and the service's
  `classify` gives each its code. A kind with no Graph code goes in its
  `local_only` list instead of `REPRESENTATIVE` (the test fails once
  `from_code` maps a code to a kind still listed there: move it then;
  none is left). A
  helper that recognizes the refusal looks through `Step`
  (`meta_whatsapp_rs::inbox::is_thread_owned_elsewhere`).
- New leaf variants need a reason in `docs/architecture.md`. Prefer an
  existing leaf.
- **Every new `Error` variant decides `Error::may_have_been_sent`** (the
  match is exhaustive on purpose): `false` only if Meta provably did
  nothing, `true` if a send may have gone out. It is the shared rule:
  integrators branch on it ("fix and resend" vs "reconcile first") and
  the OTP service removes a challenge only when it is `false`. Add a row
  per new arm to `may_have_been_sent_only_when_meta_could_have_acted`
  (a `CreditError` arm: `credit_errors_say_whether_meta_could_have_acted`).
- A refusal that is not a plain input error goes in a typed node that
  decides retry and sent-ness itself, not in a `ValidationError` (never
  retryable, never sent): the precedent is `Error::Credit(CreditError)`,
  whose `RevocationIncomplete` carries the partial report instead of
  leaving it in a log line. Reach it through a helper that looks through
  `Step` (`Error::credit()`, like `Error::graph()`), and document the
  helpers in `docs/architecture.md` § Error tree. The second is
  `Error::Conversion(ConversionError)` (`Error::conversion()`): a media
  converter's failures, each with an existing kind, `Timeout` the only
  retryable one, none ever `may_have_been_sent`.
- `anyhow` only wraps errors from code we don't own
  (`TransportError::Backend`, `StorageError::Backend`, `SinkError::Delivery`,
  `Error::Other`).
- Messages never contain secrets or full bodies (`snippet()` caps at 512
  bytes).
- `Decode`'s and `Http`'s `body_snippet` is the body's first bytes only
  when the body can hold nothing secret. In `meta-whatsapp-client`,
  decode a 2xx body with `request::decode_json` (what
  `GraphRequest::send` does), never `Error::decode(…, &resp.body)`, and
  build an `Error::Http` from a body with
  `body_snippet: request::safe_snippet(&resp.body)`, never `snippet(…)`:
  both withhold the snippet (and `decode_json` serde's message, which
  quotes values) for any body naming `paging` or `access_token`, because
  Meta's paging links can embed the token. A response that names people
  uses `send_private`; one with other secrets (key material, a Flow
  preview link, a Flow assets page's signed links) uses
  `send_withheld(placeholder)`. `request::body_guard_tests`
  scans the crate's sources (comments, literals and `#[cfg(test)]` code
  aside) and fails on a `…::decode(` whose body argument is not a literal
  or a placeholder constant, a `body_snippet` not from `safe_snippet` or a
  constant, any use of `snippet`, or a serde parse of a `body` outside
  `decode_json*`; an exception goes in its `ALLOWED` list, pinned to the
  enclosing function, with the reason.
- An error body is read bounded. `GraphRequest::send_streaming` reads a
  non-2xx body through `request::read_error_body`, at most
  `STREAMED_ERROR_BODY_CAP` (64 KiB), drops the stream, and hands what it
  read to `decode_error`: a cut-off envelope is an `Error::Http`, never a
  longer read. Never `StreamingResponse::collect()` an error body (it has
  no bound); `request::streamed_error_tests` fails on a read past the cap.
  A buffered `send` gets its body whole from the transport: bounding that
  is the adapter's.
