# Service: Rate limits, the contract and errors

Part of [Run the service: meta-whatsapp-server](../server.md).

## Rate limits

Each tenant has a budget per class of route, per replica (a deployment
of N replicas allows N times as much): writes (sends, read receipts,
media, profile changes) 20 a second with bursts of 40, reads 50 a second,
template management 2 a second, OTP issues 5 a second and OTP checks 20; Embedded Signup's routes count as writes (its attempts list as a read). A platform key acting for a tenant draws
from that tenant's budget. Past it: `429 too_many_requests`, `retryable:
true`, with `Retry-After` in seconds, before anything is read or sent.
Change them with `WA_SERVER_RATE_*` (the same for every tenant: per-tenant
limits are not settable yet). A number's registration attempts have
budgets of their own, per number ([above](registration-and-profile.md#registration-and-the-two-step-pin)). Meta's own limits (80 messages a second per
number, pair and portfolio limits) still apply and answer their own codes
(`rate_limited`, `pair_rate_limited`, …); pacing a campaign is the [broadcast API](routing-and-broadcasts.md#broadcasts)'s, at its own rate for each number.

## The contract

The whole contract is the OpenAPI document: `GET /v1/openapi.json`, or
[crates/meta-whatsapp-server/openapi/v1.json](../../../crates/meta-whatsapp-server/openapi/v1.json)
in the repository. Generate TypeScript types from it with
`npx openapi-typescript`. This contract stays: the service's axum API,
which serves it, is permanent, and remains a deployment's choice after
the default moves to CrateStack's procedures and generated client
([roadmap](../../roadmap.md) S16, design D26). Swapping the API swaps the
contract and the client with it.

## Errors

Every error answers one body:

```json
{"error": {"code": "reconnect_required",
  "message": "The number's token is no longer valid: connect it again.",
  "retryable": false, "may_have_been_sent": false, "field": null,
  "step": null, "resumable": null,
  "graph": {"code": 190, "subcode": 463, "fbtrace_id": "AXsgnV2Cm3ZMGF3dF_cfYIn", "details": null},
  "request_id": "req_4f1c2a9b0d3e5f67"}}
```

- Branch on `code`, never on `message` (the service's sentence) or on the
  status alone. Codes only grow within `v1`; treat one you do not know by
  its status class. A failure Meta reported carries Meta's error kind as
  its code (`template_not_found`, `marketing_opted_out`, …; the list is
  the `ErrorCode` schema of the OpenAPI document) and Meta's code under
  `graph`; Meta's own error message never reaches you. `graph.details` is
  Meta's text, not the service's (at most 512 characters, without control
  or format characters or line separators; never on the OTP routes, where
  it could quote the code): show it to an operator, never branch on it.
- A path called with a method it does not take is `405
  method_not_allowed`, with `Allow`.
- **Resend only when `may_have_been_sent` is `false`.** A `504 timeout`
  or a `502` may have taken effect at Meta.
- `invalid_request` names the offending `field`; `401` is always
  `unauthenticated`; a number, WABA, media id or template id of another
  tenant is `404 not_found`, like one that does not exist.
- A token Meta rejects (`190`) marks the WABA's numbers
  `reconnect_required`: later calls on those numbers answer `409
  reconnect_required` without asking Meta, until the WABA is attached
  (or onboarded) again (a WABA route, templates say, asks Meta and gets
  the same answer). It is `409` on a route naming a media or template id
  too: a dead token is never taken for a missing object, and neither is
  Meta failing (a `5xx` stays `502`).
