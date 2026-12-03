# Open questions: Security posture

Part of [Open questions](../../OPEN_QUESTIONS.md). The other sections are on
the other parts.

## Security posture

21. **quick-xml advisories (RUSTSEC-2026-0194/0195)** are ignored in
    `deny.toml`, scoped and justified: reached only via typst's CSL parsing,
    which trusted templates alone can trigger. Remove when typst upgrades.

    **Decided 2026-09-26 (coordinator, owner's delegation):** keep the
    scoped ignore, and remove it in the PR that upgrades typst past the
    advisories (`just deny` then shows the entry unused). Swappable by one
    `deny.toml` entry. No other code.
