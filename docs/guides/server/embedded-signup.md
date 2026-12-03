# Service: Embedded Signup

Part of [Run the service: meta-whatsapp-server](../server.md).

## Embedded Signup

A merchant connects their own WhatsApp number from your page, and the
service ends up holding their business token, encrypted in its vault
(roadmap M3a; scope `signup`). The library's onboarding does every step
with Meta (the code exchange, the token's check, the WABA, its owner and
its numbers verified, the token stored, the app subscribed, a Solution
Partner's credit line, the registration); the service binds the
verified WABA and all its numbers to the calling tenant, and keeps an
attempt that stopped after its token was stored, for your tenant to
resume. Set `WA_APP_ID` and `WA_ES_CONFIG_ID` (Facebook Login for
Business → Configurations), and serve the page over HTTPS from a domain
your app allows.

```text
merchant's browser       your CMS backend                 meta-whatsapp-server               Meta
"Connect" ────────────► POST /connect ─────────────────► POST /v1/signup/sessions (WA-Tenant: m42)
          ◄─ launch data ◄────────────────────────────── {state, app_id, config_id, launch_options}
FB.login(…) ─────────────────────────────────────────────────────────────────────────────► popup
          ◄─ code (30 s, single use) + WA_EMBEDDED_SIGNUP event ◄────────────────────────────┘
POST /connect/callback ► POST /v1/signup/complete ─────► redeemed for m42, onboarded ───────► exchange, verify, store,
  {state, code, event, pin}                              WABA + numbers bound to m42           subscribe, [credit line], register
```

| Route | Does |
| --- | --- |
| `POST /v1/signup/sessions` | `{coexistence?, pre_verified_phone_ids?}`: an attempt bound to your tenant for 15 minutes, and what the page needs: `{state, expires_at, app_id, config_id, graph_api_version, launch_options}` (`launch_options` is `FB.login`'s options, as they are). Asks Meta nothing |
| `POST /v1/signup/complete` | `{state, code, event, pin?}`, as the page collected them: the attempt redeemed for your tenant, then the onboarding. `200` with `{"status": "connected", "waba_id", "phone_number_ids", "steps_completed", "needs_coexistence_sync", "credit_allocation_id"?}`, or `{"status": "cancelled", "current_step"}` for a `CANCEL` event (nothing redeemed: the attempt may still complete) |
| `GET /v1/signup/attempts` | your attempts that stopped after their token was stored: `{data: [{waba_id, failed_step, updated_at, created_at}], next_cursor}` |
| `POST /v1/signup/resume` | `{waba_id, pin?}`: an attempt's steps after the stored token, again (a corrected PIN): answers as a completion, `steps_completed` starting with `load_token` |

```bash
curl -sS -X POST "$WA_SERVER/v1/signup/sessions" -H "Authorization: Bearer $KEY" \
  -H "WA-Tenant: merchant-42" -H "Content-Type: application/json" -d '{}'
curl -sS -X POST "$WA_SERVER/v1/signup/complete" -H "Authorization: Bearer $KEY" \
  -H "WA-Tenant: merchant-42" -H "Content-Type: application/json" \
  -d '{"state": "…", "code": "…", "pin": "581063",
       "event": {"type": "WA_EMBEDDED_SIGNUP", "event": "FINISH",
                 "data": {"phone_number_id": "106540352242922", "waba_id": "524126980791429"}}}'
```

- **The tenant is the credential's**, never the body's. An attempt
  another tenant started is `403 stale_attempt`, as an expired or used
  one is, and is not burnt: its own tenant still completes it. The
  state travels in bodies only (URLs reach access logs).
- **Everything is checked first**: the state, the code, the PIN (6
  digits) and the event, each `422 invalid_request` on its field, before
  the attempt is redeemed, so a malformed post keeps the attempt. A body
  over 16 KiB is `413`. A body of the wrong shape is `422` on `body`,
  never quoting what it carried.
- **The PIN is the merchant's own** (decision D6): it becomes a new
  number's two-step verification PIN, or must match the one it has.
  Typed per attempt, never stored or logged; without it the number is
  left unregistered. A coexistence number is registered already: its PIN
  is ignored.
- **One WABA, one tenant** (decision D4). A WABA another tenant holds is
  `409 waba_owned_by_another_tenant`: the one the page claims, before
  the attempt is redeemed, and the one Meta verifies, before anything is
  stored, subscribed or shared (the library's approval); the holder's
  binding and token stay as they were. Moving a WABA is the operator's
  unbind.
- **A step that stops** is `502 onboarding_failed` with its `step`,
  `resumable`, and Meta's code and trace id in `graph` (never Meta's
  text or `details`). `resumable: true`: the token was stored and the
  attempt is kept (`GET /v1/signup/attempts`); fix the cause and `POST
  /v1/signup/resume` (a new PIN after `register_phone`'s `133005`), from
  any replica or after a restart. `resumable: false`: start again (the
  code is spent). Another tenant's resume is `404 nothing_to_resume`, as
  a finished one is.
- **Coexistence** (the WhatsApp Business app's number): start with
  `{"coexistence": true}`; the contacts and history syncs run as the
  onboarding's last steps, once each (decision D7).
- **No answer, log, error, audit event or kept attempt holds the
  merchant's token**, the PIN, the code or the state. A completion and a
  resumption are `audit` events (`signup_completed`, `signup_resumed`,
  with the tenant, the WABA and the key's id).

### Several WABAs in one signup

A merchant may grant the app several WABAs in one flow (the event's
`waba_ids`). By default the service binds **one**: the **primary** WABA,
the event's `waba_id`, else the first of `waba_ids`; the answer's `waba_id`
is that WABA, and `not_bound_waba_ids` lists the others the event named,
which are not bound (give each its own signup, or turn the option on).

With `WA_SIGNUP_EVERY_GRANTED_WABA=on` the library's several-WABA
onboarding runs and every WABA the token was granted is bound to the
tenant, each with its own token record, subscription and, in Solution
Partner mode, credit line. The primary WABA gets the PIN's registration
and a coexistence sync; the others register nothing. The answer gains
`wabas`, one entry per WABA, the primary first:
`{waba_id, primary, status, phone_number_ids, failed_step?, resumable,
code?}`, `status` being:

| `status` | Meaning |
| --- | --- |
| `connected` | onboarded and bound to the tenant |
| `held` | not the primary WABA, and the vault already held a token for it: left as it was |
| `refused` | bound to another tenant (`code`: `waba_owned_by_another_tenant`): nothing stored for it, the other tenant's binding and token untouched |
| `failed` | stopped at `failed_step`; `resumable: true` when its token was stored: `POST /v1/signup/resume` with its `waba_id` finishes it |

- **Every WABA keeps the ownership rule** (decision D4). A WABA the event
  names that another tenant holds refuses the whole signup, before the
  attempt is redeemed or Meta asked: `409 waba_owned_by_another_tenant`,
  nothing bound, and the attempt completes later without that WABA. A
  grant the event did not name cannot be checked until the token says so:
  it is `held` or `refused` in `wabas`, never taken, and the others are
  still bound.
- The call fails (as a single WABA's failure does) only when no WABA
  connected; otherwise read `wabas`. Every other grant must be the
  primary WABA's business's (the library checks Meta's owner for each).
- Set per deployment, not per signup (decision D200).

### Hosted signup

Meta's hosted Embedded Signup is a link to Meta's page: no code on yours.
It returns nothing to you and names no tenant; Meta sends an
`account_update` `PARTNER_ADDED` with the merchant's `waba_id` and
`owner_business_id`. With `WA_HOSTED_SIGNUP=on` (and `WA_SYSTEM_TOKEN`,
or Solution Partner mode, whose system token is used) the service
remembers each signed `PARTNER_ADDED` for 7 days (asking Meta nothing; a
WABA a tenant or the vault already holds is skipped, as the code flow's
onboardings send one too; an unsigned or forged delivery is `401` and
remembered nowhere). **The operator claims it**, with an admin key, naming
the tenant the merchant belongs to:

```bash
curl -sS -X POST "$WA_SERVER/v1/admin/signup/hosted" -H "Authorization: Bearer $ADMIN_KEY" \
  -H "Content-Type: application/json" \
  -d '{"tenant_id": "merchant-42", "waba_id": "524126980791429", "owner_business_id": "2729063490586005", "pin": "581063"}'
```

It answers as a completion does (`steps_completed` starting with
`fetch_token`): the business token fetched from
`system_user_access_tokens` with your system token and its
`appsecret_proof`, then verified, bound to the named tenant, stored,
subscribed, funded in Solution Partner mode, and registered with `pin`
(the hosted page asks for none; choose one per number, never stored).

- **No arrival, or another business: `404 not_found`**, the answer for a
  WABA that does not exist; so is a `tenant_id` that names no tenant (a
  suspended one is `403 tenant_suspended`). Another tenant's WABA is `409
  waba_owned_by_another_tenant`, before anything is claimed. A tenant's
  key, a platform key included, is `403 forbidden`.
- **Who may claim** (decision D202, changed in review): the claim is the
  operator's because Meta's page carries no state and the WABA and
  business ids are no secrets. A route open to tenants would let one
  tenant take an arrival meant for another's merchant and have that
  merchant's business token stored under its own key. Your backend tells
  the operator (or your operator tooling calls this route) which tenant a
  merchant belongs to; an arrival is claimed once.
- A claim that stops before the token is stored is `502
  onboarding_failed` with `resumable: false` and the arrival is put back;
  one that stops after is kept as an attempt for the tenant
  (`POST /v1/signup/resume`). Off, the route is `409 signup_not_configured`
  and nothing is remembered.
- Audited: `hosted_signup_arrived` (the webhook, `origin: webhook`) and
  `hosted_signup_completed` (the operator's change: the admin key's id, the
  tenant, the WABA). Neither holds a token.

### Pre-verified numbers

Numbers you verify ahead of time, in a pool on your own business
portfolio, that a merchant picks in Embedded Signup without typing a
one-time code. The pool is yours, so its routes are the operator's (admin
key), each Meta's call with your system token
(`WA_PARTNER_BUSINESS_ID`, `WA_SYSTEM_TOKEN`; unset, `409
signup_not_configured`):

| Route | Does |
| --- | --- |
| `POST /v1/admin/pre-verified-numbers` | `{phone_number}`: add a number to the pool; `201 {id}` |
| `GET /v1/admin/pre-verified-numbers` | one page of the pool (`?phone_number=`, `?status=VERIFIED\|NOT_VERIFIED\|EXPIRED`, `?limit=`, `?cursor=`): `{data, next_cursor}` |
| `GET /v1/admin/pre-verified-numbers/{id}` | one number, its state and when its verification expires |
| `POST /v1/admin/pre-verified-numbers/{id}/code` | `{method: SMS\|VOICE, language}`: have Meta send the one-time code |
| `POST /v1/admin/pre-verified-numbers/{id}/verify` | `{code}`: check it; the number is then yours to offer for 90 days |
| `DELETE /v1/admin/pre-verified-numbers/{id}` | remove it from the pool (audited `pre_verified_number_deleted`) |
| `PUT`, `DELETE /v1/admin/pre-verified-numbers/{id}/reservation` | `{tenant_id}`: reserve the number for a tenant's launch, or release it; asks Meta nothing |

A tenant's launch offers a number only when it is reserved for it:
`POST /v1/signup/sessions` with `{"pre_verified_phone_ids": ["…"]}` (at
most 20) puts them in `launch_options` as Meta's `preVerifiedPhone`; an
unreserved id, another tenant's and a malformed one are the same `422`.
Tracking who claimed which number stays yours, as Meta says; the limits
(30 days to verify, 90 to be claimed or registered) are Meta's. Sharing a
number with a partner and listing who has it are not routes yet (they
concern Multi-Partner Solutions). The code is in no answer, log or audit
event. No step accepts terms or signs anything.

### Solution Partner mode

With `WA_ONBOARDING_MODE=solution_partner`, your credit line funds every
merchant: the onboarding adds your system user to the merchant's WABA,
checks the line does not fund it already and was not revoked, and shares
it (`whatsapp_credit_sharing_and_attach`), with **your system token,
never the merchant's**, between `subscribe_app` and `register_phone`,
in `WA_WABA_CURRENCY`. The allocation is in the answer
(`credit_allocation_id`) and on the WABA's binding. A line cannot be
taken back once attached, which is why the WABA is bound to your tenant
before anything is shared.

- **A business whose line was revoked stays revoked.** A resume or a new
  signup stops at `share_credit_line` (`502 onboarding_failed`), posting
  no share. Funding it again is your operator's explicit decision:
  `POST /v1/admin/wabas/{waba_id}/credit-line/reshare` (admin key)
  resumes the WABA's steps from its stored token, sharing the line again,
  and is an `audit` event (`credit_line_reshared`).
- A share whose answer was lost is reconciled by the library (it checks
  Meta's records before it posts again); one Meta never lists stays
  pending until an operator clears it with the library's
  `EmbeddedSignup::clear_pending_share`, which the service has no route
  for yet.

### Offboarding

- **Your tenant disconnects** (`DELETE /v1/wabas/{waba_id}`, scope
  `numbers`): the app is unsubscribed with the merchant's token, then, in
  Solution Partner mode, the line is revoked, then the token and the
  bindings are deleted. A revocation that fails deletes nothing (its
  error carries `step: revoke_credit_line`): repeat the call.
- **Meta's webhooks** (`account_update`): `PARTNER_APP_UNINSTALLED` of
  your app (`partner_app_id` is `WA_APP_ID`) and `ACCOUNT_DELETED`
  offboard the merchant the same way (the line revoked first, from the
  owner the vault recorded, else the webhook's `owner_business_id`);
  `PARTNER_REMOVED` revokes the line at once (decision D14) and leaves
  the token, whose next call answers `reconnect_required`. Either order of
  the two ends with the line revoked and the token and bindings gone.
  Each is confirmed with Graph first (`debug_token` on the stored token:
  one Meta still reports valid and granted the WABA contradicts the
  webhook, which is recorded and not acted on), unless
  `WA_SERVER_ACCOUNT_UPDATE_CONFIRMATION=signature`. The event is
  recorded first, so it reaches its tenant before the offboarding
  unbinds the WABA. A failure Meta or the database may recover from
  answers Meta `500`, and its redelivery (the event found recorded) runs
  it again; any other is logged at `warn` (target
  `meta_whatsapp_server::events`) for you to act on. A removal from a
  Multi-Partner Solution (`solution_partner_business_ids` listed) is not
  acted on: nothing tells whether your business is the partner removed;
  the event still reaches its tenant.
- **Deleting a tenant** (`DELETE /v1/admin/tenants/{id}`) in Solution
  Partner mode revokes each of its WABAs' lines the same way (decision
  D75): unsubscribed, revoked, then the token and the bindings. A
  revocation that fails deletes nothing and is the answer (`step:
  revoke_credit_line`): repeat it. Each revocation is an `audit` event
  (`credit_line_revoked`, with the key's id).
- **The operator's unbind revokes nothing**: it moves or frees a WABA,
  not end a merchant's funding. Revoke by hand (the library's
  `EmbeddedSignup::revoke_credit_line`) when that is what you mean.
- **A WABA that moves while it is offboarded** (unbound and attached to
  another tenant during the revocation's calls to Meta) keeps its new
  holder's token and binding: only the token and the binding the
  offboarding read are deleted. The disconnection answers `503`; the
  webhook is acknowledged and logged.
- **`WA_SERVER_ACCOUNT_UPDATE_CONFIRMATION=signature`** makes your app
  secret the only gate: whoever holds it can sign a delivery that deletes
  any merchant's token. Even with `graph`, what Graph cannot confirm (no
  stored token, a removal naming no WABA) is a revocation on the
  signature alone, which the reshare route undoes.
