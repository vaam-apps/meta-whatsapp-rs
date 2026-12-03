# Open questions: Embedded Signup (onboarding merchants)

Part of [Open questions](../../OPEN_QUESTIONS.md). The other sections are on
the other parts.

## Embedded Signup (onboarding merchants)

4. **Two-step PIN policy.** The caller supplies the 6-digit PIN on every
   `onboard`/`resume`; nothing generates or stores PINs. Numbers that already
   have a PIN need the merchant's current one.

   **Decided 2026-09-26 (coordinator, owner's delegation):** the caller
   supplies the PIN on every attempt; neither the library nor the service
   generates or stores one (design D6): one leak must not expose every
   number's PIN. Swappable by the integrator, who may keep PINs in its own
   secret store and pass them in. No code.

5. **Multi-WABA signups.** Only the claimed `waba_id` (else the first of
   `waba_ids`; with no claim, the newest granted WABA) is onboarded.

   **Decided 2026-09-26 (coordinator, owner's delegation):** one WABA per
   signup stays the default (the claimed one, which the merchant chose);
   onboarding every WABA the token grants becomes an opt-in option of the
   onboarding request, each WABA onboarded, bound and resumable on its
   own. Swappable by that option. Roadmap L11b.

   **Landed with roadmap L11b (2026-11-01), the library's side, its
   choices the coordinator's (owner's delegation):** the option is `OnboardingRequest::every_granted_waba(true)`, off by
   default, acted on by two new calls, `EmbeddedSignup::onboard_wabas`
   and `onboard_wabas_with_approval` (its approval called once per WABA
   and, for a Solution Partner, recorded per WABA), because `onboard`'s
   result names one WABA; `onboard` and `onboard_hosted` refuse the
   option, and `resume` ignores it. The code is exchanged and the token
   inspected once; the WABAs onboarded are the token's grants
   (`granular_scopes`, `whatsapp_business_management`, newest first:
   `solution-providers/manage-accounts`), and a session info naming one
   (`waba_id`, `waba_ids`: `embedded-signup/implementation`) the token
   was not granted refuses the signup before anything is stored. The
   claimed WABA runs with the request as it is; each other grant runs its
   own `verify_assets`, `approve`, `store_token` and tail (its own vault
   record, phone index, subscription and credit line), registering no
   number and requesting no coexistence sync (the PIN and the finish are
   the claimed number's), only when Meta reports the claimed WABA's
   owner as its owner too (a token's grants outlast a signup and, for a
   user's token, may span businesses); one the vault already holds is
   left alone (`WabaOutcome::Held`), and one stored by another
   onboarding while this one runs is not replaced (`put_if_absent`).
   Per-WABA outcomes come back in `WabasOnboarded`; a WABA that fails
   does not fail the call or stop the next, and each is resumed on its
   own. Hosted signup stays one WABA per
   `PARTNER_ADDED` webhook. Nothing new is stored. Swappable by the
   option (off: one WABA, as `onboard`) and by calling `onboard` instead.
   Roadmap L11b (landed); the service's side, M3f (landed).

   **Landed with roadmap M3f (2026-11-06), the service's side, its
   choices the coordinator's (owner's delegation), D200:** a deployment setting, `WA_SIGNUP_EVERY_GRANTED_WABA`,
   off by default; on, every WABA a signup grants is bound to its tenant
   (D4 checked on each the event names before the attempt is redeemed, and
   again in each approval), off, the primary WABA only, the answer listing
   the rest (`not_bound_waba_ids`). The setting's name is pending the
   owner's confirmation before the first release. Swappable by the
   setting (`SignupDeployment::every_granted_waba`). Roadmap M3f
   (landed).

6. **One WABA shared by several tenants.** The vault is keyed by WABA and
   knows no tenants; the last onboarding wins. `onboard_with_approval`
   lets an integrator refuse (or apply any other policy) before anything
   is stored; which policy meta-whatsapp-rs itself should default to is open. A
   Solution Partner deployment must approve (plain `onboard` is refused,
   and `resume` shares only for a WABA whose stored token record has a
   recorded approval; the owner decided on 2026-09-25 that it stays
   required), but what the approval checks is still the integrator's:
   meta-whatsapp-rs decides no tenant policy.

   **Decided 2026-09-26 (coordinator, owner's delegation):**
   meta-whatsapp-rs keeps no tenant policy of its own.
   `onboard_with_approval` stays the hook, and the reference policy is the
   service's (design D4: refuse a WABA another tenant holds, with an admin
   unbind). Swappable by the approval the integrator passes. No code.

7. **Coexistence sync.** Contacts/history sync (`smb_app_data`) must happen
   once, within 24 h of onboarding. `onboard` only flags it
   (`needs_coexistence_sync()`); should it trigger it?

   **Decided 2026-09-26 (coordinator, owner's delegation):** the sync runs
   automatically by default: onboarding gains a coexistence-sync step,
   right after a coexistence onboarding, that an option turns off (the
   service does the same, design D7). The safest choice: Meta allows the
   sync once, within 24 hours, and only offboarding and a new signup
   recover a missed one. Swappable by that option; until it lands,
   `needs_coexistence_sync()` stays the signal. Roadmap L11d.

   **Landed with roadmap L11d (2026-11-01), the library's side:** two
   steps, `sync_contacts` then
   `sync_history` (Meta's steps 1 and 2 of
   `onboarding-business-app-users`, each its own once-only call), the
   last of the tail: after `subscribe_app`, a Solution Partner's credit
   line and `register_phone` (which never runs for coexistence), because
   Meta's page starts the sync once the onboarding steps are done.
   They run when the request's `finish_kind` is coexistence and
   `OnboardingRequest::coexistence_sync` is on (the default); its
   setter, `coexistence_sync(false)`, turns them off, and
   `needs_coexistence_sync()` is unchanged. Meta's answers come back in
   `Onboarded::coexistence_sync` (`SyncOutcome::Requested` with the
   `request_id` Meta asks partners to keep, or `Refused`). Meta's
   errors page says a second request is refused (`2593107`, "exceeded
   the maximum number of times") and so is one past 24 hours
   (`2593108`); nothing documents a way to read whether a sync was
   made. So each request is claimed, before it is posted, in a plain
   JSON record (`wa.es.coexistence`, keyed by phone number id, scoped to
   the stored token record's WABA and `created_at`, so a new signup
   starts a new sync), and `resume` reads it: an accepted or refused
   request is never posted again; a Meta refusal (`SyncNotAllowed`) is
   reported, not failed (only a new signup changes it); a request Meta
   refused before doing anything (`may_have_been_sent` false) releases
   its claim and is asked again; one whose answer was lost keeps its
   claim, and `resume` fails at that step, before any request, until
   the integrator checks the webhooks and resumes with the sync off.
   Hosted signup syncs nothing (`hosted-es` onboards to Cloud API only;
   `for_hosted` names no finish). The new namespace is a stored
   identifier, pending the owner's confirmation (`docs/architecture.md`
   § Stable identifiers). M3b avoids a second call by building on these
   steps rather than calling `smb_app_data` itself: the record already
   refuses a repeat within one onboarding, and the service's own record
   of a synced number can turn the option off for a later one. Swappable
   by the option (and by calling `sync_smb_app_data` yourself). Roadmap
   L11d (landed); the service's side, M3b.

   **Confirmed 2026-11-01 (coordinator, owner's delegation; roadmap L11d
   landed):** decided for the library, the service's side carried by
   M3b, which builds on these steps rather than calling `smb_app_data`
   itself. The choices, each swappable, are the ones above and in
   roadmap L11d's Decided note: two steps after the credit-line steps,
   in Meta's order; Meta's refusals reported as `SyncOutcome::Refused`;
   a claim released only when `!may_have_been_sent()`; a lost answer's
   way out manual and documented (a call clearing a pending claim is a
   follow-up); the option `coexistence_sync(bool)`, on by default; the
   record never expires. The record's namespace, `wa.es.coexistence`,
   and its layout stay the owner's to confirm before the first release
   (`docs/architecture.md` § Stable identifiers). Swappable by the
   option. Roadmap L11d (landed), M3b.

8. **Token expiry and refresh.** The expiry is recorded; nothing refreshes.
   Today the merchant redoes Embedded Signup.

   **Decided 2026-09-26 (coordinator, owner's delegation):** no refresh.
   Running Embedded Signup again stays the way back (the service answers
   `409 reconnect_required`), and the expiry is surfaced before it lapses:
   a signal a configurable time ahead in the library, an event and a
   metric in the service. `access-tokens` describes business tokens as
   needing no re-authentication and documents no refresh call, so what can
   still lapse is a grant the merchant removes or lets expire; should Meta
   add a refresh, a refresher behind a trait slots in. Roadmap L11e (the
   library's signal) and M3e (the service's event).

   **Landed with roadmap L11e (2026-11-01), the library's side, its
   choices proposed to the coordinator (owner's delegation):**
   `TokenVault::token_expiry(waba_id, lead)` reports a stored token as
   `TokenExpiry::Never` (no `expires_at`), `Fresh`, `ExpiresSoon`
   (`now + lead` included: a boundary token is warned about, not missed)
   or `Expired` (`expires_at <= now`, as `is_expired`), on the vault's
   clock. The lead is the caller's, per call; `DEFAULT_EXPIRY_LEAD` is 7
   days: business tokens default to never expiring
   (`facebook-login/facebook-login-for-business`), and one generated to
   expire lasts 60 days, so a week leaves time to run Embedded Signup
   again. It reads the record's clear `expires_at`, not the sealed one:
   no key, no token in memory, no write, and the stored format
   unchanged; the clear copy is not authenticated (whoever writes the
   store can change the answer, as they can delete the record), so
   `StoredBusinessToken::expiry` answers on the decrypted record for a
   caller who wants the authenticated copy. A per-record check, not a
   listing: the vault cannot enumerate its records, so the caller walks
   its own WABAs (the service, its bindings). The answer is stateless:
   notifying once per `(waba_id, expires_at)` is the caller's (M3e's).
   Not recorded, so not reported: `debug_token`'s
   `data_access_expires_at` (0 for business tokens in Meta's examples);
   adding it would change the stored record. Swappable: the lead per
   call, and the classification is one function (`TokenExpiry::at`) a
   caller can replace on `expires_at`. Roadmap L11e (landed); the
   service's event, M3e.

   **Landed with roadmap M3e (2026-11-05), the service's side, its
   choices the coordinator's under the owner's delegation, swappable, as
   design D180 to D183:** a
   `token_expiring` event for the WABA's tenant only, `{event, waba_id,
   expires_at}` (D182), told only for an `ExpiresSoon` token, with one
   setting, `WA_SERVER_TOKEN_EXPIRY_LEAD` (7 days, or the outbox
   retention when that is shorter, `off`; an explicit lead past the
   retention is refused at start) (D180); once per token and expiry by
   the outbox's own key, no marker stored (D181); a task of its own under
   a leader-lock turn every 10 minutes, and a counter by outcome,
   `wa_server_token_expiry_events_total` (D183). A token found already
   expired is not told. The event type, setting, metric, key label and
   lock name stay the owner's to confirm before the first release
   (`docs/architecture.md` § Stable identifiers). Swappable by the
   setting and by `TokenExpiring::outbox_key`. Roadmap M3e (landed).

9. **Vault key custody and rotation cadence.** The integrator supplies the
   AES-256 key(s); rotation is supported but not scheduled.

   **Decided 2026-09-26 (coordinator, owner's delegation):** custody stays
   the integrator's (a secret manager; the service reads `WA_VAULT_KEY` or
   its `_FILE`), and rotation stays on demand (`TokenVault::rotate`,
   `meta-whatsapp-server vault rotate`). The documented cadence: at least
   yearly, and at once on a suspected exposure, dropping the old key only
   when the rotation reports no failure. Swappable: the schedule is the
   operator's. The cadence goes into `docs/guides/production.md` with M3's
   rotation work. Roadmap M3a.

<!-- 11 follows 9 in this section: a list of its own. -->

11. **App-only install / Hosted Embedded Signup.** Not integrated; the
    launch options cover the default and coexistence flows.

    **Decided 2026-09-26 (coordinator, owner's delegation):** integrate
    both. App-only install is already a launch feature
    (`FeatureName::AppOnlyInstall`, refused with coexistence). Hosted
    Embedded Signup (`embedded-signup/hosted-es`) is a second way into the
    same onboarding: the `PARTNER_ADDED` `account_update` webhook starts
    it, the business token comes from `system_user_access_tokens` with an
    `appsecret_proof` instead of a code exchange, and the steps after it
    are the existing ones (verify, store, subscribe, register). Swappable:
    both are opt-in, and the code-exchange flow is unchanged. Roadmap L11a.

    **Landed with roadmap L11a (2026-11-01), the library's side, its
    choices the coordinator's (owner's delegation):**
    `EmbeddedSignup::onboard_hosted` (and `_with_approval`) takes a `HostedSignup` (the webhook's
    `waba_info.waba_id` and `owner_business_id`) and the system user
    token as an explicit argument; the app secret is the
    `AppCredentials`' one. The token request is `fetch_only=true`, as
    `hosted-es` step 5 sends it (a fetch is replayed as a read, a
    generation never is); a WABA whose owner, as Meta reports it, is
    another business than the webhook's is refused (when Meta reports
    none, none is stored, as in the code flow); `debug_token` runs on
    the fetched token, assuming hosted signup's business tokens carry
    `granular_scopes` naming the WABA (one that does not fails closed);
    a WABA the vault already holds is refused before any request,
    because `PARTNER_ADDED` also comes for code-flow and coexistence
    onboardings and redeliveries, and storing again would replace the
    held token unasked. The integrator's, documented: re-onboarding a
    held WABA (delete it first), the tenant binding (in the approval:
    the webhook names no tenant) and the PIN (the hosted page asks for
    none; as #4 keeps, nothing generates or stores it). Hosted signup
    reuses the code flow's steps and vault record, so nothing new is
    stored. Swappable by `HostedSignup::token_request` (the request) and
    by not calling `onboard_hosted` (the code flow is unchanged); the
    held-WABA refusal by deleting the record first. Roadmap L11a
    (landed); the service's side, M3f (landed).

    **Landed with roadmap M3f (2026-11-06), the service's side, its
    choices the coordinator's (owner's delegation), D201 and D202:** the service remembers a signed
    `PARTNER_ADDED` for 7 days (`wa.es.hosted`) when `WA_HOSTED_SIGNUP` is
    on (off by default), and the operator claims it:
    `POST /v1/admin/signup/hosted` (admin key) names the tenant, the WABA
    and its business. Not a tenant route: the ids are no secrets, so a
    tenant naming both could take an arrival meant for another tenant's
    merchant and have that merchant's business token stored under its own
    key. D4, the arrival claimed once and the put-back stay. The setting,
    the stored name, the route and the audit action are pending the
    owner's confirmation before the first release. Swappable by a tenant
    route over the same core call (`Signups::complete_hosted`), or an
    operator-assigned reservation like D203's. Roadmap M3f (landed).

12. **Launch option shape.** `pre-filled-data` shows
    `whatsAppBusinessAccount` both as `{ids: …}` and `{id: [...]}`; the code
    uses the worked example (`{id: [...]}`) and sends `business.id` as a
    string. Confirm in Meta's Integration Helper before relying on pre-fill.

    **Decided 2026-09-26 (coordinator, owner's delegation):** keep the
    worked example's shape (`whatsAppBusinessAccount: {id: [...]}`,
    `business.id` as a string), pinned by its test. A check in Meta's
    Integration Helper stays a verification task before production relies
    on pre-fill. Swappable: the shape is one serializer. Roadmap L25 (the
    check; code only if the helper shows another shape).
