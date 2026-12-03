# Open questions: Naming and publishing

Part of [Open questions](../../OPEN_QUESTIONS.md). The other sections are on
the other parts.

## Naming and publishing

2. **`meta_whatsapp_rs::client` is both a module and a function** (the
   production client shortcut). Rustdoc links need `mod@`/`fn@`.
   Alternative: `meta_whatsapp_rs::connect(token)`.

   **Decided 2026-09-26 (coordinator, owner's delegation):** keep
   `meta_whatsapp_rs::client` as both the module and the shortcut; rustdoc
   links keep `mod@` and `fn@`. The safest choice: nothing breaks.
   Swappable by adding `connect(token)` later as an alias, which is
   additive. No code.
