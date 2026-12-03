# Open questions: Product details

Part of [Open questions](../../OPEN_QUESTIONS.md). The other sections are on
the other parts.

## Product details

23. **Groups `add_participants`.** In Meta's reference, but the groups guide
    says participants can't be added manually. Kept, with a warning.

    **Decided 2026-09-26 (coordinator, owner's delegation):** keep
    `add_participants`, with its warning: Meta's reference documents it,
    and Meta's refusal reaches the caller as an error. Swappable: callers
    need not call it. No code.

24. **`Analytics::set_button_click_tracking`** acts on a template but lives
    in analytics (where Meta documents it); move to templates later?

    **Decided 2026-09-26 (coordinator, owner's delegation):** keep it in
    analytics, where Meta documents it. Swappable by an additive alias in
    templates, should one be wanted. No code.

25. **Typst default date.** `Renderer::new()` has none, so templates calling
    `datetime.today()` fail until `with_today` is set, rather than printing a
    wrong date on an invoice.

    **Decided 2026-09-26 (coordinator, owner's delegation):** keep failing
    until `with_today` is set: an invoice never carries a wrong date.
    Swappable: `with_today` sets the date. No code.

26. **In-App Signup Terms of Service.** Creating the first signup accepts
    Meta's marketing messages terms on the business's behalf — a legal
    decision, not a technical one.

    **Decided 2026-09-26 (coordinator, owner's delegation):** the code
    decides nothing legal, so the acceptance is exposed as an explicit
    operator action, and accepting is the deployer's act. The library
    already keeps it explicit (`SignupPolicy::accept_terms()`, which no
    other call sets); the service exposes it as an audited operator
    action, off until the deployment enables it, never taken
    automatically. Swappable: nothing accepts unless a deployment asks.
    Roadmap M5i.

<!-- 45 follows 26 in this section: a list of its own. -->

45. **The Marketing Messages API's max-price agreement.** Max price
    (`marketing-messages/pricing/enroll-max-price`) is a beta a WABA
    joins by signing Meta's beta agreement through the API: a legal act
    on the business's behalf. Nothing wrapped it before roadmap L13
    (parity row 137).

    **Decided 2026-09-26 (coordinator, owner's delegation):** the code
    decides nothing legal. The library exposes the agreement as its own
    explicit call, which no other call makes (a max-price send never
    signs it); the service exposes it as an audited operator action, off
    until the deployment enables it. Signing is the deployer's act, for
    their own deployment. Swappable: nothing signs unless a deployment
    calls it. Roadmap L13 and M5h.

    **Confirmed 2026-11-01 (coordinator, owner's delegation; roadmap L13
    landed):** decided for the library, the service's side carried by
    M5h. The library
    exposes the agreement only as the explicit
    `MarketingBusiness::sign_max_price_agreement` (`POST
    /{BUSINESS_ID}/max_price_agreements` with `signer_name` and
    `signer_email`), sent once whatever the retry policy, which no
    other call makes: no send, duplicate, reach estimate, template
    update or builder signs, and Meta's refusals for want of the
    agreement (`100`, a duplicate's HTTP 403) are returned, not
    answered by signing (`MarketingBusiness::max_price_agreement` only
    reads its state). The partner allow list no longer exists: Meta's
    changelog of 2026-10-01 removed it with the open beta (a partner's
    accepted agreement covers the client WABAs shared with or managed by
    it), so no per-client act remains to expose. M5h exposes signing as
    an explicit, audited operator action, off by default. Why: AGENTS.md
    § Decisions, "Legal acts": the code decides nothing legal, and
    signing is the deployer's act, for their own deployment. Swappable
    by not calling it: nothing signs unless a deployment calls it.
    Roadmap L13 (landed) and M5h.

    **Landed with roadmap M5h (2026-11-06), the service's side, its
    choices decided by the coordinator the same day under the owner's
    delegation, swappable (design D231):** the agreement is the admin route
    `POST /v1/admin/businesses/{business_id}/max-price-agreement`, the
    operator's explicit act, off until `WA_SERVER_LEGAL_ACTS=on` (`403
    feature_not_available`, nothing asked of Meta), then one request with
    the operator's own token and one audit event naming the admin key,
    never the signer's name or email; no other route signs it, and a
    refusal for want of the agreement is Meta's, returned as it is. The
    route, the audit action and the setting's second meaning are pending
    the owner's confirmation before the first release. Swappable by the
    setting (leave it off). Roadmap M5h (landed).
