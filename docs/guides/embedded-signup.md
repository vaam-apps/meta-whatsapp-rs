# Embedded Signup: merchants connect their own number

**Goal:** a merchant of your CMS clicks "Connect WhatsApp", goes through
Meta's popup, and your backend ends up holding their business token,
encrypted, routable by phone number id, with webhooks flowing and the
number registered.

meta-whatsapp-rs implements Embedded Signup v4 for a **Tech Provider** (each merchant
adds a payment method and pays Meta) or a **Solution Partner** (your
credit line pays for every merchant you onboard), chosen once per
deployment: see [Solution Partner mode](embedded-signup/solution-partner.md#solution-partner-mode).
Example: [`embedded_signup.rs`](../../crates/meta-whatsapp-rs/examples/embedded_signup.rs),
a **Tech Provider** server (it calls plain `onboard`, which Solution Partner
mode refuses); the Solution Partner flow is in the skill's
[`solution_partner.rs`](../../skills/meta-whatsapp-rs-embedded-signup/examples/solution_partner.rs),
partner-led business verification in its
[`business_verification.rs`](../../skills/meta-whatsapp-rs-embedded-signup/examples/business_verification.rs),
and [hosted Embedded Signup](embedded-signup/variants.md#hosted-embedded-signup-no-page-code) (Meta's
own page, started by the `PARTNER_ADDED` webhook) in its
[`hosted_signup.rs`](../../skills/meta-whatsapp-rs-embedded-signup/examples/hosted_signup.rs).
Agent skills:
[`meta-whatsapp-rs-embedded-signup`](../../skills/meta-whatsapp-rs-embedded-signup/SKILL.md),
[`meta-whatsapp-rs-token-vault`](../../skills/meta-whatsapp-rs-token-vault/SKILL.md).
Run the example with a tenant bearer token (`WA_TENANTS`, a stand-in for
your CMS's own login; it refuses to start without one); it listens on
`127.0.0.1` unless `WA_BIND` names another address:

```text
TOKEN=$(openssl rand -hex 32)   # the demo tenant's bearer token: paste it into the page
WA_TENANTS='{"demo-merchant": {"token": "'"$TOKEN"'"}}' \
  WA_APP_ID=… WA_APP_SECRET=… WA_ES_CONFIG_ID=… \
  cargo run -p meta-whatsapp-rs --example embedded_signup --features axum
```

```text
browser (merchant, signed in to your CMS)      your backend                         Meta
POST /whatsapp/connect ───────────────────────► SignupSessions::start(merchant)
     ◄── {state, options} ─────────────────────┘
FB.login(callback, options) ─────────────────────────────────────────────────────► popup
     ◄── code (30 s, single use) + WA_EMBEDDED_SIGNUP message event ───────────────┘
POST /whatsapp/connect/callback {state, code, event, pin}
                                               ► redeem(state, merchant)
                                                 EmbeddedSignup::onboard ─────────► exchange code, debug_token,
                                                   └► TokenVault (by WABA, by number)  verify WABA + number,
                                                                                      subscribe app,
                                                                                      [share credit line],
                                                                                      register
```

## The parts

The guide is split into pages, in reading order.

- [Set up and start](embedded-signup/start.md): 1. On Meta's side; 2. Wire the backend once; 3. Start an attempt; 4. The page.
- [Complete and resume](embedded-signup/complete.md): 5. Complete: redeem, then onboard; 6. Resume.
- [The token vault, routing and offboarding](embedded-signup/vault.md): 7. The token vault; 8. Route inbound webhooks to merchants; 9. Offboarding.
- [Solution Partner mode](embedded-signup/solution-partner.md)
- [Solution Partner mode: offboarding and verification](embedded-signup/solution-partner-offboarding.md)
- [Several WABAs, hosted signup and pre-verified numbers](embedded-signup/variants.md): Several WABAs in one signup; Hosted Embedded Signup: no page code; Pre-verified numbers: no code for the merchant.
- [Coexistence](embedded-signup/coexistence.md): Coexistence (merchants keeping the WhatsApp Business app).

## Pitfalls

- Retrying `onboard`: the second call fails at `exchange_code` and hides
  the real error. Resume instead.
- Using `sessions.consume` and comparing tenants yourself: a wrong tenant
  burns the state. `redeem` checks inside and does not burn it.
- Trusting the event's ids: they are claims. `onboard` verifies them; never
  write the vault from them yourself.
- Logging the code, the posted event, a token or the PIN. Their types
  redact `Debug`; `expose_secret()` does not.
- Leaving the callback's body size unbounded (the example allows 16 KiB).

## Decisions

Read [OPEN_QUESTIONS.md § Embedded Signup](../open-questions/embedded-signup-onboarding-merchants.md#embedded-signup-onboarding-merchants)
before production. Each was a product call, decided on 2026-09-26 under
the owner's delegation; where the decision needs code, the code still
does what "Today" says until its roadmap item lands (#3, Tech Provider
or Solution Partner, was decided on 2026-09-24: both, one per
deployment; on 2026-09-25 the owner decided to revoke at once on every
removal, to keep the approval required, to let an operator clear a lost
share, and to keep marking a business on offboarding, all above):

| # | Question | Today | Decided |
| --- | --- | --- | --- |
| 4 | Two-step PIN policy | you pass a 6-digit PIN on every `onboard`/`resume`; nothing generates or stores it (the example asks the merchant each time) | keep it so |
| 5 | Multi-WABA signups | by default only the claimed (or first, or newest granted) WABA is onboarded; with `OnboardingRequest::every_granted_waba(true)`, `onboard_wabas` onboards every granted WABA, each on its own, reporting each in `WabasOnboarded` (L11b) | the default stays; every granted WABA as an option (roadmap L11b, landed) |
| 6 | One WABA shared by several tenants | the vault is keyed by WABA; the last onboarding wins unless your `onboard_with_approval` refuses it (required for a Solution Partner, whose approval is recorded; the policy is still yours) | keep it so: no tenant policy in the library |
| 7 | Coexistence sync | the last two steps of a coexistence onboarding (`sync_contacts`, `sync_history`), each posted once; `OnboardingRequest::coexistence_sync(false)` turns them off (L11d) | automatic after a coexistence onboarding, with an option to turn it off (roadmap L11d) |
| 8 | Token expiry and refresh | expiry recorded and reported a lead time ahead (`TokenVault::token_expiry`, roadmap L11e); nothing refreshes | no refresh; the expiry surfaced before it lapses (roadmap L11e, landed; the service's event, M3e) |
| 9 | Vault key custody and rotation cadence | you supply keys; rotation supported, not scheduled | custody yours; rotation on demand, at least yearly |
| 11 | App-only install, Hosted Embedded Signup | both integrated: the `app_only_install` launch feature, and `onboard_hosted` from the `PARTNER_ADDED` webhook (L11a) | integrate both, opt-in (roadmap L11a) |
| 12 | Pre-fill shape | follows Meta's worked example; confirm in the Integration Helper | keep the worked example's shape |

## Not handled

Partner-led business verification, Multi-Partner Solutions and
migration intents are their own client modules, outside this flow
(`client::business_verification`, `client::partners`), and so is the
pre-verified number pool (`client::waba`, [above](embedded-signup/variants.md#pre-verified-numbers-no-code-for-the-merchant)).
Not handled: token refresh, PIN storage and recovery, your tenant model,
tracking who claimed which pre-verified number, and a Tech Provider
merchant's billing setup ([coverage.md](../coverage.md) rows 1 and 28).
