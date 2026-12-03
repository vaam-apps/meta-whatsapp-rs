# Embedded Signup as a Solution Partner

Part of [Embedded Signup: merchants connect their own number](../embedded-signup.md).

## Solution Partner mode

A Solution Partner pays Meta for its merchants through its own credit
line (and invoices them); meta-whatsapp-rs shares that line with every merchant it
onboards. You are liable to Meta for every message sent on a shared line,
and a line cannot be changed or taken back from a WABA once attached. It
is one choice per deployment (the owner's decision on 2026-09-24):
configure it at startup, or leave it out for the Tech Provider flow, whose
requests are unchanged.

On Meta's side: Solution Partner status and a credit line (its id:
`client.with_token(system_token).credit_lines().list(&your_business_id, &[])`);
a system user with the business_management permission and an Admin or
Financial Editor role on your portfolio, its token and its id.

```rust
use meta_whatsapp_rs::client::credit_lines::WabaCurrency;
use meta_whatsapp_rs::client::embedded_signup::{CreditSharing, SolutionPartner};

let es = client
    .embedded_signup(AppCredentials::new(AppId::new(app_id)?, app_secret))
    .solution_partner(
        SolutionPartner::new(system_token, system_user_id, credit_line_id)
            .method(CreditSharing::ShareAndAttach) // Meta's current method, the default
            .default_currency(WabaCurrency::Usd), // AUD, EUR, GBP, IDR, INR or USD
    );
// Per merchant, from your billing records (never the browser): checked
// before the code is exchanged.
let request = request.currency("EUR".parse::<WabaCurrency>()?);
// Required: plain `onboard` is refused. Reserve the WABA for the merchant
// atomically in the approval, before anything is stored or shared (§5).
let done = es.onboard_with_approval(&request, &vault, |verified| async move {
    reserve_for_merchant(&verified.waba_id, merchant_id).await // put_if_absent, not a lookup
}).await?;
```

**The approval is required.** A Solution Partner deployment refuses plain
`onboard` before the code is exchanged (`CreditError::ApprovalRequired`),
because the approval is the last point where a line can still be kept from
a WABA. `onboard_with_approval` records the approval in the vault's credit
ledger (`StoredCredit::approved_at`), bound to the token record it stores
(`StoredCredit::approved_token_created_at`), and `resume` shares only for a
WABA approved so: a token stored without one (onboarded in Tech Provider
mode before the deployment switched, by an older meta-whatsapp-rs, or stored again
since, e.g. by a Tech Provider onboarding after an offboard) fails
`resume` at step `approve` until `resume_with_approval` approves it once.
The approval stays required (the owner confirmed it on 2026-09-25).
Which merchant may have a WABA stays your policy (open decision 6).

`onboard_with_approval` then runs, following Meta's Solution Partner order
(subscribe, share the credit line, register):

| After `subscribe_app` | Request | Token |
| --- | --- | --- |
| `assign_system_user` (share-and-attach only) | `POST /{waba}/assigned_users?user=<system user>&tasks=["MANAGE"]` | your system user's |
| `share_credit_line`: the check | `GET /{credit line}/owning_credit_allocation_configs?receiving_business_id=<owner>`; per record found (and the one recorded in the vault) `GET /{allocation}?fields=receiving_business,request_status`, `GET /{allocation}?fields=receiving_credential`; `GET /{waba}?fields=primary_funding_id` | yours; the merchant's for `primary_funding_id` |
| `share_credit_line`, share-and-attach | `POST /{credit line}/whatsapp_credit_sharing_and_attach?waba_currency=…&waba_id=…` | your system user's |
| `share_credit_line`, share-then-attach | `POST /{credit line}/whatsapp_credit_sharing?receiving_business_id=<owner>` (only when no active record exists), then `POST /{credit line}/whatsapp_credit_attach?waba_currency=…&waba_id=…` | yours, then the **merchant's** for the attach |

- The owner is the business Meta reports for the WABA
  (`owner_business_info`, read in `verify_assets`), never the
  `business_id` the browser sent.
- **The currency** must be the merchant's billing currency, from your
  records: it sets what Meta charges you, and a credit line cannot be
  changed once attached (only a new WABA gets another one). Without one on
  the request or as the default, `onboard` refuses before spending the
  code; a Tech Provider request naming one is refused too. The first
  currency is sealed in the vault before the first share is posted; a
  `resume` or a later onboarding of the WABA naming another is refused.
- **It checks before it posts.** When an active record (no
  `request_status`: Meta documents only `DELETED`) has the WABA's
  `primary_funding_id` as its receiving credential, nothing is posted, so
  onboarding a WABA that is already funded posts nothing. A share whose
  answer is lost (a timeout, a 5xx: it may have gone through) is
  `CreditError::Reconcile`, not retryable, so no automatic retry posts it
  again; a later `resume` checks first, and posts again only when no
  record funds the WABA and its `primary_funding_id` is empty. That
  assumes Meta shows a share in both as soon as it applied it, which it
  does not document (and the two-call method's share alone funds
  nothing, so for it only the lookup tells). The ledger flags each post
  until its allocation is recorded (`StoredCredit::pending_share`); a
  flagged share that no record explains, on a WABA something funds, is
  `CreditError::Reconcile`: check in Meta Business Suite before anything
  else (one that is not there, an operator clears: `clear_pending_share`,
  below). A two-call share whose attach Meta refused is
  `CreditError::AttachFailed`: the share went out and is recorded, and
  `resume` attaches it without sharing again. Without the owner business
  (`owner_business_info`, which Meta's docs show on every WABA) nothing
  can be checked or revoked, so nothing is shared
  (`CreditError::OwnerUnknown`).
- **One onboarding at a time.** The credit step holds a per-WABA lease,
  renewed right before each post; a second onboarding of the WABA, or one
  whose lease a slow step outlived, posts nothing more and is
  `CreditError::Busy` (`EmbeddedSignup::is_credit_step_busy`, retryable:
  resume later). Its `posted` is `true` when the two-call method had
  already shared (and recorded) the line before it lost the lease: the
  attach is what a later `resume` does. The lease lasts 300 s: keep the
  client's request timeout (`ClientBuilder::timeout`, 30 s by default)
  well below it, so no post outlives it. A post that does anyway and
  whose answer is lost (or not recorded) flags its share pending again,
  even if an operator cleared the flag meanwhile.
- **A revoked business stays revoked.** When `revoke_credit_line` marked
  the business revoked, or Meta reports only `DELETED` records for it,
  `onboard_with_approval` and `resume` refuse (`CreditError::Revoked`,
  `EmbeddedSignup::is_credit_line_revoked`) unless the request says
  `.reshare_after_revocation()`; a record whose `request_status` Meta does
  not document is refused the same way (`CreditError::StatusUnknown`).
  Funding a merchant again is your decision, taken on one onboarding but
  business-wide in effect (a successful re-share clears the business's
  marker, so its other WABAs are no longer refused either). A
  revocation that runs while a share is posted ends with the line revoked
  or the share reported: the revocation writes its marker before it looks
  anything up, and the share reads the marker after its post, also when
  the post's answer was lost. A share that finds a new or changed marker
  revokes by business what it may have made: `CreditError::Revoked` with
  `posted` once that is revoked, else `CreditError::Reconcile`, with the
  share kept pending in the ledger. The revocation, for its part, reports
  a WABA whose share is pending and of which it revoked nothing as
  `RevocationIncomplete` with `share_pending` (retryable), never as done,
  and while the share is pending a later `onboard_with_approval` or
  `resume` of that business answers `Reconcile`, not `Revoked`.
- Every refusal is a `CreditError` (`err.credit()`), with its own
  `is_retryable()` and `may_have_been_sent()`; branch on those, never on
  the text.
- The allocation comes back as `Onboarded::allocation_config_id` and is
  recorded, with the owner and the currency, in the vault's credit ledger
  (`vault.credit(&waba_id)`), which `vault.delete` leaves in place.
- Under a Multi-Partner Solution without messaging permission, `MANAGE`
  is refused on the merchant's WABA: set
  `SolutionPartner::system_user_tasks` to granular tasks including
  `WabaTask::ManageBilling`.
