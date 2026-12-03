# Open questions: Webhooks

Part of [Open questions](../../OPEN_QUESTIONS.md). The other sections are on
the other parts.

## Webhooks

15. **Dedup lease length.** 60 s by default (`with_lease`): a delivery that
    finds another request mid-delivery gets 503 and Meta retries.

    **Decided 2026-09-26 (coordinator, owner's delegation):** keep 60 s:
    the sink path takes far less, and Meta's retry answers the `503`.
    Swappable by `with_lease`. No code.
