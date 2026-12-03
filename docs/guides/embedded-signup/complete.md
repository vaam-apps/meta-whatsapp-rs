# Embedded Signup: complete and resume

Part of [Embedded Signup: merchants connect their own number](../embedded-signup.md).

## 5. Complete: redeem, then onboard

```rust
use meta_whatsapp_rs::client::embedded_signup::{
    EmbeddedSignup, EmbeddedSignupEvent, FinishKind, Onboarded, OnboardingRequest, SignupCode,
    SignupSessions, SignupState, TokenVault, steps,
};
use meta_whatsapp_rs::client::phone_numbers::TwoStepPin;
use meta_whatsapp_rs::prelude::*;

pub enum Completed {
    Connected(Onboarded),
    NotFinished(EmbeddedSignupEvent), // cancelled, errored or unknown: nothing to onboard
    StaleAttempt,                     // expired, already used, or another merchant's state
    Resumable { waba_id: WabaId, request: OnboardingRequest, error: Error }, // token stored, tail failed
}

pub async fn complete(
    es: &EmbeddedSignup, sessions: &SignupSessions, vault: &TokenVault,
    merchant_id: &str, // from YOUR session, never from the page
    state: &str, code: String, event: &str, pin: Option<TwoStepPin>,
) -> meta_whatsapp_rs::Result<Completed> {
    // Local checks first: a malformed post must not burn the attempt.
    let state = SignupState::parse(state)?;
    let code = SignupCode::new(code)?;
    let event = EmbeddedSignupEvent::from_json(event)?;
    let Some(kind) = event.finish_kind() else { return Ok(Completed::NotFinished(event)) };
    let mut request = OnboardingRequest::from_event(code, &event)?;
    if let (FinishKind::Finish, Some(pin)) = (kind, pin) {
        request = request.register_with_pin(pin); // only Cloud API numbers are registered
    }
    if !sessions.redeem(&state, merchant_id).await? {
        return Ok(Completed::StaleAttempt);
    }
    // Tech Provider. A Solution Partner deployment refuses plain `onboard`
    // (before spending the code): call `es.onboard_with_approval(&request,
    // vault, |verified| …)` and reserve the WABA for `merchant_id` in it.
    match es.onboard(&request, vault).await { // the code is spent: never call this twice
        Ok(onboarded) => {
            save_merchant_waba(merchant_id, &onboarded.waba_id).await; // your tenant ↔ WABA table
            Ok(Completed::Connected(onboarded))
        }
        // Every step after store_token: the token is kept, `resume` redoes them.
        Err(error @ Error::Step {
            step: steps::SUBSCRIBE_APP | steps::ASSIGN_SYSTEM_USER | steps::SHARE_CREDIT_LINE
                | steps::REGISTER_PHONE,
            ..
        }) => {
            let Some(waba_id) = request.session.primary_waba_id().cloned() else { return Err(error) };
            save_merchant_waba(merchant_id, &waba_id).await;
            Ok(Completed::Resumable { waba_id, request, error })
        }
        Err(error) => Err(error), // an earlier step: the merchant starts again
    }
}
```

The PIN is the merchant's: registering a Cloud API number sets it as the
number's two-step verification PIN, or must match the one it already has.
Parse it with the other inputs (`TwoStepPin::new`, exactly 6 digits) before
`redeem`, so a typo does not burn the attempt; never log or store it; never
register every merchant's number with one PIN of yours, which one leak would
expose. Without a PIN the number is left unregistered (a later `resume`
with one registers it). Who chooses and keeps PINs is
[decided](../embedded-signup.md#decisions) (4): you, per attempt; nothing stores them.

`onboard` runs these steps; every failure is `Error::Step { step, source }`
with the names in `embedded_signup::steps`:

| Step | Does | On failure |
| --- | --- | --- |
| `exchange_code` | code → business token | start over (the code is spent) |
| `debug_token` | inspects the new token | start over |
| `verify_assets` | the WABA is among the token's grants, its owner is read from Meta, the number belongs to the WABA | start over; a mismatch means the browser's ids were wrong |
| `approve` | `onboard_with_approval` (required for a Solution Partner) and `resume_with_approval`: your check of what Meta verified, recorded in the credit ledger in Solution Partner mode | nothing was stored, subscribed or shared; the merchant starts again if you allow it. A Solution Partner's `resume` fails here when no approval is recorded: `resume_with_approval` once |
| `store_token` | encrypts the token into the vault, indexes every number of the WABA | fix the store, start over |
| `subscribe_app` | `POST /{waba}/subscribed_apps` | fix, then `resume` |
| `assign_system_user` | Solution Partner, share-and-attach only: your system user on the merchant's WABA | fix, then `resume` |
| `share_credit_line` | Solution Partner only: checks, then shares your credit line | fix, then `resume` (it checks before it posts); a business whose line was revoked is refused unless the request opts in |
| `register_phone` | `POST /{number}/register` with the PIN | fix (often the PIN), then `resume` |
| `sync_contacts` | coexistence only, unless the request turns it off: `POST /{number}/smb_app_data`, the contacts ([below](coexistence.md#coexistence-merchants-keeping-the-whatsapp-business-app)) | fix, then `resume` (with `finish_kind` set) within 24 hours of onboarding; it never posts a request again once it may have reached Meta |
| `sync_history` | the same, the message history | as `sync_contacts` |

The token is stored **before** the steps after it on purpose: a wrong PIN
(`ErrorKind::TwoStepVerification`, 133005) must not cost the merchant the
whole popup again. Registration counts against 10 per 72 hours; 133016
locks the number for 72 hours and is never retried automatically.

**Checks on the verified ids belong before the store.** To refuse a WABA
that another of your merchants already connected (or a business you do
not serve), use `es.onboard_with_approval(&request, &vault, |verified| async move { … })`
instead of `onboard`: the closure receives the `VerifiedOnboarding` (WABA,
owner business, numbers, all checked with Meta) right after
`verify_assets`, and an error from it stops the flow at step `approve`
with nothing stored, subscribed or shared. Reserve the WABA for the
merchant in **one atomic write** there (`put_if_absent`, an insert on a
unique key): with a lookup then a write, two merchants onboarding the same
WABA at once both pass. Checking after `onboard` returns is too late for a
Solution Partner: the credit line is attached by then, and an attached
line cannot be taken back from the WABA, which is why a Solution Partner
deployment refuses plain `onboard`. Which merchant may have a WABA is your
policy: meta-whatsapp-rs decides none ([decided](../embedded-signup.md#decisions), 6).

## 6. Resume

```rust
// `resume` acts with whatever token is stored for the WABA you name:
// check that it belongs to the calling merchant first.
if !merchant_owns_waba(&merchant_id, &waba_id).await { return Err(forbidden()) }
let request = request.register_with_pin(TwoStepPin::new(corrected_pin)?);
let done = es.resume(&waba_id, &request, &vault).await?; // the steps after store_token only
```

A Solution Partner's `resume` shares the credit line only for a WABA whose
approval the ledger records for the token record now stored
(`onboard_with_approval` records it for the token it stores); for a token
stored without one, or stored again since, it fails at step `approve`
before any request: call
`es.resume_with_approval(&waba_id, &request, &vault, |verified| …)` once,
with the same tenant check as at onboarding.

After a restart you no longer have the `OnboardingRequest`; rebuild one
with no code from the session info you saved when onboarding failed
(`SessionInfo` is `Serialize`), or from an empty one:
`OnboardingRequest::for_resume(saved_session).register_with_pin(pin)`.
`resume` needs no code and sends none; `onboard` and
`onboard_with_approval` refuse a code-less request with a
`ValidationError` on `code` before any request, since their first step
exchanges it. With no number named, `resume` registers the first number
stored for the WABA (the onboarded one); without `register_with_pin` it
only subscribes. A coexistence onboarding's request has `finish_kind` set
from the event; `for_resume` leaves it `None`, so set it from what you saved:
then registering such a number is refused locally, and `resume` finishes
its sync steps (without it, `resume` runs none).
(Until roadmap L4, the request needed a placeholder code that `resume`
ignored.)
