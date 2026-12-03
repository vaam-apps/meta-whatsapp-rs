# Open questions: API conventions

Part of [Open questions](../../OPEN_QUESTIONS.md). The other sections are on
the other parts.

## API conventions

Found by the conventions reviews of 8ee6fab (27–29; counts are from that
commit). #27 (one catch-all shape for open enums) landed with roadmap
L20a and is deleted (CHANGELOG, "Open questions closed").

28. **`#[non_exhaustive]` policy.** 25 of the 144 `Deserialize` structs in
    meta-whatsapp-client have it (all in the onboarding modules), none of the 104 in
    meta-whatsapp-webhooks; every macro-generated enum has it, the hand-written
    `Other(String)` enums in analytics and calling do not, so naming a new
    value there is a breaking change. The attribute lets Meta's additions
    land without a major version, but integrators then cannot build these
    types with struct literals (for example in their own tests). Decide per
    kind (response structs, webhook payloads, enums) and write the rule in
    `docs/architecture.md`.

    **Decided 2026-09-26 (coordinator, owner's delegation):**
    `#[non_exhaustive]` on every response struct, webhook payload struct
    and open enum (Meta adds fields and values), never on request or
    builder types; integrators build test values through constructors or
    from JSON fixtures. The rule goes into `docs/architecture.md`. A
    breaking change for integrators (struct literals and exhaustive
    matches of those types stop compiling), made before the first
    release. Swappable per kind. Roadmap L20b.

    **Landed with roadmap L20b:** the rule is in `docs/architecture.md`
    (§ The `#[non_exhaustive]` rule) and enforced by
    `crates/meta-whatsapp-rs/tests/non_exhaustive.rs`. The entry stays
    until the CHANGELOG lists it under "Open questions decided" and
    nothing cites it.

29. **axum and sqlx: re-exports or your own pins?** Both are re-exported
    (`meta_whatsapp_rs::webhooks::axum`, `meta_whatsapp_rs::adapters::store::postgres::sqlx`)
    and their rustdoc says to use the re-export; the README and examples
    now do the same, and the examples no longer pin sqlx. A consumer's own
    `axum = "0.8"` still unifies with it. The alternative, telling
    integrators to pin their own versions and dropping the re-exports, was
    not taken; confirm the direction.

    **Decided 2026-09-26 (coordinator, owner's delegation):** keep the
    re-exports (today's direction); an integrator's own compatible pin
    still unifies with them. Swappable: a re-export is one line. No code.
