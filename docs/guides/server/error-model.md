# Service: the error model

Part of [Run the service: meta-whatsapp-server](../server.md). This is
section 5 of the service's design, word for word. The service's tests read
the table of section 5.2: when you add a code to the service, add it there too.

## 5. Error model

### 5.1 Body

```json
{"error": {"code": "customer_service_window_closed",
  "message": "More than 24 hours since the customer's last message: send a template.",
  "retryable": false, "may_have_been_sent": false, "field": null, "step": null, "resumable": null,
  "graph": {"code": 131047, "subcode": null, "fbtrace_id": "AbCdEf", "details": "…"},
  "request_id": "req_01J8Z6Q4M3"}}
```

`code` is stable (codes only grow within `v1`; an unknown one is handled
by its status class). `message` is the service's sentence for the code,
never Meta's message or an input value. `graph` appears when Meta answered
with an error; `details` is Meta's text, not the service's: dropped on OTP
and signup routes, and elsewhere opt-in per route, without control or
format characters or line separators (they could forge a log line), at
most 512 characters.

### 5.2 Codes and statuses

Meta-derived codes are the snake_case `ErrorKind` name
(`ErrorKind::TemplateParameterMismatch` → `template_parameter_mismatch`),
defined once in the library by `ErrorKind::as_str()` and pinned by a test
(L1): `ErrorKind` is non-exhaustive, so a service-side mapping would turn
each new kind into `unknown` silently.

| HTTP | Codes | Meaning |
| --- | --- | --- |
| 422 | `invalid_request` (local validation, with `field`), `invalid_parameter`, `unsupported_message_type`, `recipient_not_supported`, `undeliverable`, `template_parameter_mismatch`, `template_not_found`, `template_text_too_long`, `template_policy_violation`, `template_rejected`, `sample_template_not_allowed` (Meta's `hello_world` from a number that is not one of its public test numbers), `invalid_cursor` (Meta's `131059`, a groups cursor that expired or is corrupted), `group_participant_not_found` (`131212`), `join_request_not_found` (`131213`), `idempotency_key_reused` | fix the request; nothing was sent |
| 409 | `customer_service_window_closed`, `thread_owned_elsewhere` (Meta's `131070`, a service message without owning the thread, and the inbox's local refusal while another app owns it), `marketing_opted_out`, `blocked_by_business`, `experiment_holdout`, `template_paused`, `template_disabled`, `template_syncing`, `template_unavailable`, `template_limit_reached`, `group_limit_reached` (`131204`, `131211`), `group_creation_disabled` (`131214`), `group_partially_applied` (`131201`, Meta's `206` is a success the routes answer `partial`: this is the code where it comes as an error), `recipient_terms_not_accepted` (`131203`), `calling_not_enabled` (`138000`, `138015`, `138018`), `call_permission_missing` (`138006`: ask the person for a call permission), `call_permission_already_granted` (`138017`), `call_already_ongoing` (`138003`), `flow_unavailable`, `registration`, `two_step_verification`, `sync_not_allowed`, `duplicate_onboarding`, `number_not_connected`, `reconnect_required` (also Meta's `authentication` on a stored token: a merchant's, or an attached WABA's once stored), `waba_owned_by_another_tenant` (also a phone number another tenant holds), `tenant_exists`, `idempotency_in_progress`, `outcome_unknown`, `otp_not_configured` (roadmap M3c: no OTP settings for the tenant and no default OTP tenant, or the sending number is no longer its holder's), `signup_not_configured` (roadmap M3a: no `WA_APP_ID` or `WA_ES_CONFIG_ID`), `erasure_not_configured` (roadmap M2f: no `WA_SERVER_ERASURE_KEY`), `number_still_bound` (roadmap M5f3, D382: the operator's purge of a number's group records, asked for a number still bound to a tenant; nothing deleted), `erasure_crosses_binding` (roadmap M2f, D90: the number has a history cut, its WABA or itself moved from another tenant, and the inbox's erasure cannot stop at it), `webhooks_not_configured` (roadmap M2c: no `WA_SERVER_DATA_KEY`), `resumable_upload_not_configured` (roadmap M5c1, D128: no `WA_APP_ID`, so no app to open an upload session under), `webhook_endpoint_limit_reached` (roadmap M2c: 10 endpoints a tenant) | a state must change first |
| 403 | `permission`, `account_restricted`, `country_restricted`, `payment`, `feature_not_available`, `marketing_not_allowed`, `group_suspended` (`131207`), `calling_temporarily_disabled` (`138014`); `forbidden`, `tenant_suspended`, `stale_attempt` | not allowed, by Meta or the service |
| 429 | `rate_limited` (Meta's throttling codes, `ErrorKind::RateLimited`: 4, 80007, 130429, 613 (the call-permission read's limit), and the Graph API's Business Use Case limits 80008, 80009, 80014), `pair_rate_limited`, `group_rate_limited` (`131208`, never retryable: D171), `call_limit_reached` (`138002`, `138005`, `138009`, `138012`, never retryable: D242), `spam_rate_limited`, `ecosystem_engagement_limit`, `classification_limit_reached`, `too_many_requests`, `too_many_streams` | `Retry-After` when known (the service's own limits, `too_many_requests` and `too_many_streams`: Meta's wait is not forwarded); `retryable` says whether waiting helps (false for 131048, 131049) |
| 404, 410, 413 | `not_found`, `nothing_to_resume`; `cursor_expired`; `payload_too_large`, `media_too_large` | |
| 428 | `idempotency_key_required` (a refund without an `Idempotency-Key`, D56) | send the request again with a key; nothing was sent |
| 502 | `service_unavailable`, `unknown`, `upstream` (non-Graph answer), `integrity`, `media_download_failed`, `media_upload_failed`, `onboarding_failed`, `call_connection_failed` (`138004`, `138007`, `138019`, `138020`: the call may have connected, D242), `call_media_timeout` (`138021`-`138023`), `media_conversion_failed` (roadmap M5c1, D131: the deployment's converter is missing, lacks an encoder, ran past its time (retryable), answered another format or was killed; nothing was sent) | Meta or the network failed |
| 504 | `timeout` | no answer in time: a send may have gone out |
| 503, 500 | `storage_unavailable`, `shutting_down`; `internal` (configuration, an undecryptable vault record) | |
| 401, 405 | `unauthenticated`; `method_not_allowed` | no valid key (step 1 of [§3.3](https://github.com/vaam-apps/meta-whatsapp-rs/blob/74a41ab/docs/design/server.md#33-authorization-order), before anything else); the path exists, not with this method |

### 5.3 Was it sent?

Every error from a sending route carries `may_have_been_sent`
(`Error::may_have_been_sent`) and `retryable` (`Error::is_retryable`). The
rule the docs and the SDK teach: resend only when `may_have_been_sent` is
`false`; otherwise reconcile through `status_updated` events, whose
`data.status.biz_opaque_callback_data` is your `callback_data` (Meta's
name for it; after a `504` it is all you have) and `data.status.id` the
message id a `202` answers, or repeat with the same `Idempotency-Key`,
which never sends twice. The service adds no send retries of its own.

### 5.4 Idempotency keys

- `Idempotency-Key` on sends, inbox replies, OTP issue, uploads,
  template creation, (since M2g) marking a conversation read, since
  roadmap M3d a verification code's request, a registration and a
  deregistration (D67: a registration's canonical input is its number
  and region, never its PIN) and, since roadmap P2, a payment
  configuration's creation, a new OAuth link and a refund (whose kept
  answer has no OAuth link: the link is a credential the records do not
  store; a refund **requires** one, `428 idempotency_key_required`
  without it: D56) and, since roadmap M5c2, a display name's request
  (D163), scoped to the tenant; stored with a hash of the
  operation and its canonical input (the number or WABA the path names,
  decoded, and the body: D27, built in roadmap S6; never the method or
  the path's spelling, so a key means the same through every API
  adapter), the state and the final answer.
- A request inserts the key `in_progress` (unique), runs, stores the answer.
  A repeat with the same body gets it back (`Idempotent-Replayed: true`); a
  different body is `422 idempotency_key_reused`; a concurrent one `409
  idempotency_in_progress`.
- **Released when the outcome proves nothing was sent**
  (`may_have_been_sent` is false: validation, 4xx, throttling), so the
  caller may retry with it; otherwise kept, success or not: a key never
  sends twice. After a crash the key reads as unknown once its lease (twice
  the Graph timeout) ends: repeats get `409 outcome_unknown` with
  `may_have_been_sent: true`, never a new send.
- Kept 24 h (`WA_SERVER_IDEMPOTENCY_TTL`). Callers derive keys from their
  own records (`order:1234:shipped`) and set `callback_data` to the same.
- **The operator's creating POSTs** (roadmap M5j2, D255, D290 to D294):
  the business verification submission and the solution creation take the
  key too, scoped to the **admin key** (an admin key has no tenant): the
  records' scope is `admin/<key id>`, a name no tenant id can spell (a
  tenant id never holds a `/`). The fingerprint is the operation and the
  canonical body (no tenant, no path); the answer kept is the receipt or the
  new solution's id, never the request, so a submission's documents are
  stored nowhere. A legal act checks the gate before the key is read.
- **The pool's and the hosted claim's POSTs** (roadmap M5j3, D292, D350,
  D351): the pool's `request-code` (a second code is a second message to
  the number) and `add` (a second pool entry), and the hosted claim, take
  the key the same way (`admin/<key id>`, the operation and the canonical
  body; the code request's fingerprint also holds the pool number's id, the
  claim's holds the `pin` only as present). A claim that proves nothing was
  sent (a refusal, a `404`, Meta's `4xx`) puts the arrival back **and**
  releases the key; one Meta may have received (a timeout, a `5xx`) puts
  the arrival back and keeps its answer, so a repeat with that key gets it
  back and runs no second onboarding: claim again under a new key. `verify`
  takes none.
