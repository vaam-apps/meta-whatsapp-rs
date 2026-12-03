# Service: Partner APIs

Part of [Run the service: meta-whatsapp-server](../server.md).

## Partner APIs

What a Tech Provider or Solution Partner does beyond onboarding (roadmap
M5j, design D250 to D257; Meta's `solution-providers/partner-led-business-verification`,
`solution-providers/multi-partner-solutions`,
`solution-providers/support/adding-waba-to-mps`,
`reference/user/assigned-whatsapp-business-accounts-api` and
`pricing/change-billing-currency`). Two kinds of caller:

- **The operator** (an admin key) acts with the deployment's own partner
  business and system token, the pair the pool of pre-verified numbers
  uses (`WA_PARTNER_BUSINESS_ID` and `WA_SYSTEM_TOKEN`, or a Solution
  Partner's); without them every route answers `409 signup_not_configured`.
- **A tenant** (the scope `partners`, **pending the owner's confirmation
  before the first release**, which no other scope grants) acts on a WABA
  of its own, with that WABA's token.

**Legal and irreversible acts.** Eight calls state something about a
business, act for it, cannot be taken back or move a business's assets. Each is taken
only when the deployment sets `WA_SERVER_LEGAL_ACTS=on` (off by default):
off, it is `403 feature_not_available` and nothing is asked of Meta; on, it
is audited, and nothing in the service takes one by itself or as part of
another route. The gate is answered before the body is read, so with the
setting off a malformed body is still `403`, never `422`. The evidence, page
by page, is D250 (D250 to D257: the coordinator's decisions of 2026-11-06
under the owner's delegation, each swappable).

| Act | Why | Who |
| --- | --- | --- |
| a business verification submission | a statement of a customer business's legal identity, with its documents; three submissions per customer | operator |
| accepting a solution | Meta: "solutions cannot be declined once they have been accepted" | operator |
| rejecting a solution | the reject page: "permanent and cannot be undone" | operator |
| accepting a deactivation request | the solution becomes `DEACTIVATED` and onboards no client | operator |
| the Marketing Messages API onboarding request (the partner Intent API) | emails every admin of a business an invitation to accept the Marketing Messages API's terms, and keeps contacting them; the invitation is not the acceptance (a person accepts in Meta Business Suite), but it acts for the business and cannot be recalled, so it is gated as the stricter choice (design D431) | operator |
| a solution migration intent | asks a client to move its WABA to another partner; Meta accepts for the client after 90 days | tenant |
| a billing migration's start | clones the WABA under a new currency or payment method | tenant |
| a billing migration's resumption | switches the numbers' billing; the old WABA can no longer send | tenant |

Not legal acts, audited all the same: creating a solution (it binds nobody
until the partner accepts), asking for a deactivation, rejecting a
deactivation request.

### The operator's routes

| Route | Does |
| --- | --- |
| `POST /v1/admin/partners/business-verifications` | submit a customer business (`client_business_id`) with one to three `documents` (`file_name`, `content_base64`): PDF, JPEG or PNG, 5 MiB each, the content of the type the name says, all checked before any request (bodies up to 21 MiB). `201` with `verification_attempts` and `attempts_left`; never repeated after a timeout; the outcome arrives as an `account_update` event |
| `GET /v1/admin/partners/business-verifications?client_business_id=&cursor=` | the submissions made, with Meta's `rejection_reasons` |
| `POST`, `GET /v1/admin/partners/solutions` | create (`name`, `partner_app_id`, `owner_permissions`, `partner_permissions`; takes an `Idempotency-Key`) `201`; list (`role`, `limit`, `cursor`) |
| `GET /v1/admin/partners/solutions/{id}`, `…/partners` | a solution with its owner, permissions and partners (read it before accepting); its partners |
| `GET /v1/admin/partners/client-businesses` | the businesses onboarded through the deployment's app |
| `POST …/solutions/{id}/accept`, `…/reject` | legal acts, `204` |
| `POST …/solutions/{id}/deactivation-request`, `…/deactivation-request/accept`, `…/deactivation-request/reject` | ask, accept (a legal act), reject; `204` |
| `GET /v1/admin/partners/users/{user_id}/wabas` | the WABAs assigned to a system user (`id`, `name`) |
| `POST /v1/admin/partners/businesses/{business_id}/marketing-onboarding` | the partner Intent API (roadmap M5h2): email the end business's admins an invitation to accept the Marketing Messages API's terms, and set a migration intent on its on-behalf-of WABAs that lack one. Optional body `{solution_id}`; `200 {request_id}`. A legal act: `403 feature_not_available` with nothing asked of Meta unless `WA_SERVER_LEGAL_ACTS=on`; on, one request through the deployment's partner token, never replayed by the service, audited `marketing_onboarding_requested`. It takes an `Idempotency-Key` (scoped to the admin key): a retry after a `504` under the same key reads the kept answer instead of inviting the admins again. Meta's `1752041` (already invited) and the other refusals are answered by their code, never their text |
| `GET /v1/admin/partners/client-wabas?onboarding_status=&cursor=` | the client WABAs shared with the deployment's business, by Marketing Messages API onboarding status (`ELIGIBLE`, `ONBOARDED`, comma separated, both when absent): `{data: [{id, name, timezone_id, message_template_namespace}], next_cursor}`. `ELIGIBLE` finds who the Intent API can onboard |

**The solution token is never served**: it is a bearer credential for a
client's assets, so no route, answer, log or audit event carries it
(hosted Embedded Signup, above, is where the service uses a client's
business token through a solution, and it stores it in the vault). The
operator's changes are admin routes and the library never replays them
(a submission counts towards the customer's three). The two that create
something, the business verification submission and the solution creation,
take an `Idempotency-Key` (roadmap M5j2, design D290 to D294), **scoped to the
admin key**: the same key string under a tenant's key, or under another
admin key, is another record. Repeat a request after a `504` with the same
key and body and you get the first answer back (`Idempotent-Replayed: true`),
Meta asked once; the same key with another body is `422
idempotency_key_reused`. The service keeps the answer (the receipt's counts,
the new solution's id), never the request, so no document is stored. The
gate still answers first: with `WA_SERVER_LEGAL_ACTS` off a submission is
`403 feature_not_available` whatever its key. The other admin POSTs (accept,
reject and the deactivation calls change a state Meta refuses to change
twice, and the max-price agreement carries a token) take none: after a `504`,
read the solution first.

The pool's `POST /v1/admin/pre-verified-numbers` (add) and
`…/{id}/code` (a second code is a second message to the number) and the
hosted claim, `POST /v1/admin/signup/hosted`, take the same optional
`Idempotency-Key` (roadmap M5j3, design D350 and D351), the same way: a
repeat after a `504` gets the first answer back and Meta is asked once, and
another body, or for the code another number, is `422
idempotency_key_reused`. A claim keeps the arrival's one-claim rule: a
claim that proves nothing was sent (`not_found`, a refusal, Meta's `4xx`)
puts the arrival back and leaves the key free, so the same key retries; one
Meta may have received (a timeout, a `5xx`, or a `503` after Meta
onboarded the WABA, such as one that moved before the connection was
confirmed) puts the arrival back and the key keeps the answer, so repeat it
to read it and claim again under a new key. The PIN is never stored, and is not compared: a repeat under the
same key with another PIN gets the first answer. The pool's `verify` takes
no key (a code twice is harmless).

### A tenant's WABA

| Route | Does |
| --- | --- |
| `GET /v1/wabas/{waba_id}/business-verification` | the WABA's `business_verification_status` as Meta says it, and `verified` |
| `POST /v1/wabas/{waba_id}/solution-migration-intents` | `{"solution_id"}`: `201` with the intent's `id`; an `Idempotency-Key`; a legal act |
| `GET …/solution-migration-intents/{intent_id}` | the intent, read with the WABA's token and answered only if it names this WABA (as its `destination_waba` or its `waba`); another's, or one that names none, is `404` |
| `POST /v1/wabas/{waba_id}/billing-migrations` | `{"currency", "extended_credit_id"?}`: `201`; an `Idempotency-Key`; a legal act. The new WABA needs a payment method before it is resumed (a credit card cannot be attached by the API) |
| `GET …/billing-migrations/{migration_id}` | the migration's `status` (`READY_TO_COMPLETE` is the cue to resume) and the new WABA |
| `POST …/billing-migrations/{migration_id}/resume` | complete it; a legal act; not repeated after a timeout |

**A migration is its WABA's, or it does not exist** (D256): the service
remembers, under the namespace `wa.server.billing_migration`, which tenant
and WABA started each migration, and reads that record before it asks Meta
anything, so another WABA's, another tenant's and an unknown id are `404`
with Meta not asked. A migration started outside the service (in Meta
Business Suite) is not readable through it.

Not offered: moving a phone number between partners (Meta's page: not
supported on the new account model), a WABA's own solutions, and the
solution token.
