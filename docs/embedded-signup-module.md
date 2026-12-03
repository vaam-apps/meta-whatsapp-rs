# How the Embedded Signup module onboards

Part of [meta-whatsapp-rs architecture](architecture.md).

### Embedded Signup (`meta_whatsapp_client::embedded_signup`)

The most important flow. Frontend (Facebook JS SDK) runs `FB.login` with
the app's configuration id; the page receives a `WA_EMBEDDED_SIGNUP`
message event (`FINISH` with `waba_id`, `phone_number_id`, `business_id`;
`CANCEL` with `current_step`; `ERROR`) and a short-lived `code`. The backend:

1. `exchange_code(code)` → business integration system user token
   (`GET /oauth/access_token?client_id&client_secret&code`, no bearer).
2. Optionally `debug_token` (app token) to confirm granular scopes and the
   WABA ids the token can reach — used when the session info is missing.
3. `waba(waba_id).subscribe_app(Option<&CallbackOverride>)`
   (`POST /{waba}/subscribed_apps`) so webhooks flow; `Some` sends this
   WABA's webhooks to another callback.
4. `phone_number(id).register(&TwoStepPin, Option<&DataLocalizationRegion>)`
   for Cloud API numbers (two-step PIN; optional local storage).
5. Persist the token in `TokenVault` (on `KvStore`, **encrypted at rest**
   with AES-256-GCM under an integrator-supplied key, key id recorded for
   rotation) keyed by WABA id, with a phone-number → WABA index.

`EmbeddedSignup::onboard(&request, &vault) → Onboarded` (Tech Provider;
Solution Partner mode requires `onboard_with_approval`) runs, in order:
exchange code → `debug_token` → **verify** that the WABA id from the browser
event is among the token's grants and that the phone number belongs to that
WABA (browser-supplied ids are never trusted — otherwise one merchant could
overwrite another's vault entry) → [`onboard_with_approval` only: the
integrator's **approval** of the verified WABA, owner and numbers, whose
refusal stops the flow before anything is written] → **store** the token →
subscribe app →
[Solution Partner mode: add the partner's system user to the WABA → share
the credit line] → register number. The token is stored *before* the
fallible later steps because the code is single-use and short-lived:
storing last would lose the token whenever a later step fails (e.g. wrong
PIN, `133005`).
`verify_assets` also reads the WABA's owning business from Meta
(`owner_business_info`); a `business_id` claimed by the browser is ignored
(it is what credit-line sharing keys on). Every number Meta lists on the
WABA is stored in the phone → WABA index, so onboarding a second number
never unroutes the first. `resume(&waba_id, &request, &vault)` loads the
stored token and reruns the steps after `store_token`, refusing a session that names
another WABA or an unverified number; `request.code` is not used, so after
a restart a caller builds the request with no code,
`OnboardingRequest::for_resume(saved_session)` (`onboard` refuses a
code-less request before any request). `SignupSessions::redeem(state, tenant)` checks the tenant
inside the library, is single-use, and does not consume the state on a
tenant mismatch. Hosted Embedded Signup
(`onboard_hosted(&HostedSignup, &system_token, &request, &vault)`, from the
`PARTNER_ADDED` `account_update` webhook's WABA and owner business) runs
`"fetch_token"` (`POST /{business}/system_user_access_tokens` with the
system token's `appsecret_proof` in a form body) in place of
`exchange_code`, then the same steps, writing the same vault record; the
WABA's owner as Meta reports it must be the webhook's, and a WABA the vault
already holds is refused before any request (`PARTNER_ADDED` also comes for
the code flow's onboardings), and one stored after that read is not replaced
(`store_token` stores only where none is, `put_if_absent`). Several WABAs in one signup (roadmap L11b,
`OPEN_QUESTIONS.md` #5): with `OnboardingRequest::every_granted_waba(true)`
(off by default), `onboard_wabas(&request, &vault) → WabasOnboarded` (and
`onboard_wabas_with_approval`, its approval called once per WABA) exchanges
the code and inspects the token once, refuses a signup whose session info
names a WABA the token was not granted, then runs `verify_assets` to the end
of the tail for each granted WABA on its own (its own vault record, phone
index, approval, subscription and credit line), the claimed one first with
the request as it is, the others registering and syncing nothing, refused
unless Meta reports the claimed WABA's owner as theirs, left alone when the
vault holds them and stored only where it still holds none (`put_if_absent`);
a WABA that fails is reported in its
`WabaOutcome`, the next one runs, and each is resumed on its own. `onboard`
and `onboard_hosted` refuse the option. Nothing new is stored. Each failure is
`Error::in_step("exchange_code" | "debug_token" | "verify_assets" |
"approve" | "store_token" | "subscribe_app" | "assign_system_user" |
"share_credit_line" | "register_phone")`; `offboard` adds
`"revoke_credit_line" | "delete_token"`. **Retrying the whole
`onboard` call is not safe** (the code is spent); retry with `resume()`.
`LaunchOptions` builds the JSON for `FB.login` `extras` (version,
`featureType` — incl. coexistence `whatsapp_business_app_onboarding`,
`setup` pre-fill). `SessionInfo` parses the message event.
`SignupSessions` (on `KvStore`) binds an opaque state id to the merchant that
started the flow, so a callback can't be attributed to another tenant.
