# Solution Partner deployments

> **Verified against meta-whatsapp-rs 42e6fd1c486feffcde54d676b7e799a618e1a94b (2026-09-25).** Also checked against Meta's
> `solution-providers/share-and-revoke-credit-lines`,
> `solution-providers/manage-system-users` and
> `webhooks/reference/account_update` pages as fetched on 2026-09-24, and
> `solution-providers/partner-led-business-verification` and
> `embedded-signup/website-optional` as fetched on 2026-09-25.
> Code: [examples/solution_partner.rs](../examples/solution_partner.rs),
> [examples/business_verification.rs](../examples/business_verification.rs),
> [examples/partner_solutions.rs](../examples/partner_solutions.rs).

A **Solution Partner** pays Meta for its merchants through its own credit
line and invoices them; a **Tech Provider**'s merchants add their own
payment method. meta-whatsapp-rs supports both, **one per deployment**: configure
`SolutionPartner` once at startup, or leave it out. You are liable to Meta
for every message sent on a shared line, and a line cannot be changed once
attached to a WABA: the rules below exist for that.

## On Meta's side

- Solution Partner status and a credit line; its id from
  `CreditLines::list` (your system user token, once).
- A system user with the business_management permission, and Admin or
  Financial Editor on your portfolio; its token and its id.
- Under a Multi-Partner Solution without `WabaTask::Messaging`,
  `WabaTask::Manage` is refused on the merchant's WABA: pass granular
  tasks including `WabaTask::ManageBilling` with
  `SolutionPartner::system_user_tasks`.

## Configure once

```rust
let Some(p) = partner else { return Ok(es) }; // Tech Provider: merchants add a payment method
let mut sp = SolutionPartner::new(p.system_token, p.system_user_id, p.credit_line_id)
    .method(CreditSharing::ShareAndAttach); // Meta's current method (the default)
if let Some(code) = p.default_currency {
    sp = sp.default_currency(code.parse::<WabaCurrency>()?); // only the six Meta lists
}
Ok(es.solution_partner(sp))
```

`CreditSharing::ShareThenAttach` is Meta's newer two-call method (share
with the verified owner business, then attach with the merchant's token).

## Per merchant: the currency

```rust
Ok(match merchant_currency {
    Some(code) => request.currency(code.parse::<WabaCurrency>()?),
    None => request, // SolutionPartner::default_currency, or a validation error
})
```

Take it from your billing records for the merchant, never from the
browser: it sets what Meta charges you. Without one, `onboard` fails
**before** the code is exchanged. The first currency is sealed in the
vault before the first share is posted; a `resume` or a new onboarding of
the WABA naming another is refused. A Tech Provider request with a
currency is refused.

## Approve before anything is shared (required)

A Solution Partner deployment refuses plain `onboard` before the code is
exchanged (`CreditError::ApprovalRequired`): onboard with
`onboard_with_approval`, and reserve the WABA for the tenant in **one
atomic write**. A lookup, then a write, lets two tenants onboarding the
same WABA at once both pass.

```rust
es.onboard_with_approval(request, vault, |verified| async move {
    reserve(reservations, &verified.waba_id, tenant).await
})
.await
```

```rust
let key = StoreKey::new("tenant.waba", waba_id.as_str());
let mine = tenant.as_bytes().to_vec();
if reservations
    .put_if_absent(&key, mine.clone(), Expiry::Never)
    .await?
    .is_some()
{
    return Ok(()); // reserved for this tenant just now
}
match reservations.get(&key).await? {
    Some(bound) if bound.value == mine => Ok(()), // this tenant again: a retry, a reconnect
    _ => Err(ValidationError::new("waba_id", "connected to another merchant").into()),
}
```

The approval sees what Meta verified (`VerifiedOnboarding`: WABA, owner
business, numbers) and runs before `store_token`. A refusal is
`Error::Step` `approve`, and nothing is stored, subscribed or shared.
Check tenants here, not after `onboard`: by then the line is attached.
Which tenant may have a WABA is your policy; meta-whatsapp-rs decides none
(`OPEN_QUESTIONS.md` #6).

~~Plain `onboard` shared the line, and `resume` shared for any stored
token~~ (until 1a7b5bf): on an older pin, gate with `onboard_with_approval`
yourself.

The approval is recorded in the vault's credit ledger
(`StoredCredit::approved_at`) for the token record onboarding stores
(`StoredCredit::approved_token_created_at`), and `resume` shares only for
a WABA whose stored token record was approved: a token stored without
one (onboarded in Tech Provider mode before the deployment switched, by
an older meta-whatsapp-rs, or stored again since) fails `resume` at step `approve`
until you call `resume_with_approval` once. ~~An approval held for any
later token of the WABA~~ (until e0f7e58).

## What `onboard_with_approval` adds

After `subscribe_app` and before `register_phone` (Meta's order):

| Step | Does | Token |
| --- | --- | --- |
| `assign_system_user` | `POST /{waba}/assigned_users` (share-and-attach only) | your system user's |
| `share_credit_line` | checks, then shares; records the allocation in the vault's credit ledger | yours; the attach of the two-call method uses the merchant's |

`share_credit_line` **checks before it posts**: a share whose answer was
lost may have gone through, and Meta refuses a second attach. It reads
your line's records for the owner business and the allocation it
recorded, each with its `request_status`, and posts nothing when an
active one already funds the WABA. A lost answer (a timeout, a 5xx) is
`CreditError::Reconcile`, **not retryable**: do not retry at once; a later
`resume` checks first, and posts again only when nothing funds the WABA
(Meta does not document that its records show an applied share at once).
~~A timed-out share is returned as the retryable transport error~~
(until e0f7e58). `Onboarded::allocation_config_id` and
`TokenVault::credit` carry the result. Every refusal is typed:
`err.credit()` is a `CreditError`, with its own `is_retryable()` and
`may_have_been_sent()`:

| `CreditError` | Means | Then |
| --- | --- | --- |
| `Busy` | another onboarding of the WABA holds the step (or this one's lease expired); `posted`: the two-call method had shared (and recorded) the line before it lost the lease | retryable: `resume` later (it attaches without sharing again) |
| `Revoked` | the business's line was revoked (`posted`: a revocation raced this share, which was revoked at once or is recorded for the next revocation) | `reshare_after_revocation`, your decision |
| `StatusUnknown` | a record's `request_status` is a value Meta does not document | wait, or opt in |
| `OwnerUnknown` | Meta reported no owner business: nothing can be checked or revoked | not shared; ask Meta |
| `Reconcile` | a share may be live: its answer was lost, a racing revocation could not find it, or a share with no recorded outcome and the WABA funded by something | not retryable; check Meta Business Suite before anything else |
| `AttachFailed` | the two-call method shared (recorded) and the attach was refused | fix the request, then `resume` |
| `ApprovalRequired` | plain `onboard`, or `resume` of an unapproved WABA or token | `onboard_with_approval` / `resume_with_approval` |

`Reconcile`, and a revocation left with records naming no business, are
`ErrorKind::Unknown`: a person has to look.

**A revoked business stays revoked.** After `revoke_credit_line`, or when
Meta reports only `DELETED` records for the business, `onboard_with_approval`
and `resume` refuse (`EmbeddedSignup::is_credit_line_revoked`). Funding the
merchant again is your decision, made on one onboarding but **business-wide
in effect**: a successful re-share clears the business's revocation marker,
so its other WABAs are no longer refused either. Never set it on every
onboarding; gate it (the example's `reconnect` spends a grant):

```rust
request.reshare_after_revocation()
```

The rest of this reference, from a merchant leaving to what Meta's pages leave open, is in
[solution-partner-offboarding.md](solution-partner-offboarding.md).
