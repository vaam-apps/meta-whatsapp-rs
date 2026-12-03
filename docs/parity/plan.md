# Parity: the plan and how to keep it true

Part of [Parity](../parity.md).

## Plan to parity

[roadmap.md](../roadmap.md) cites every partial and gap row from a PR-sized
item, each naming its crate, what it comes after and its decisive test:

- **The service's modular split** (S1–S18 and U1–U4, design D26): a framework-free
  core with ports, CrateStack as the default API and store once S16
  flips them (its licence, design D20 (a), decided by the owner on
  2026-11-02: yes; CrateStack in the workspace since S10, one procedure,
  not served), the axum API (permanent, the swap
  target) and the sqlx store kept, MongoDB later (the library's MongoDB
  stores since S17, the service's bundle S18). Row 112, and the
  ground every service milestone below builds on.
- **The bot framework**, a new library crate `meta-whatsapp-bot`:
  commands, middleware, compile-time plugins and markdown replies (B1,
  done; rows 17, 85–88), subcommands and flags (B1b, done; row 85), rich
  replies beyond text (B1c, done; row 17), paced broadcast (B2, done; rows
  89, 92; D29), durable scheduling (B3, done; row 90; D29), and retention
  and auto-delete after the `ConversationStore` port change (B4, after L5,
  done; row 91).
- **Library gap batches** (L4–L26), by crate and topic: every library
  partial or gap row not in the bot framework or payments.
- **Service milestones**: M2a–M2h (inbox, SSE, webhooks-out, D25,
  erasure, the inbox's other routes, a number's own move record),
  M3a–M3f (Embedded Signup, OTP, coexistence), M4 (packaging), M5a–M5l
  (routes for the modules parity requires, the bot and broadcast APIs
  included).
- **Payments** (India, Brazil; P1a–P1d, P2, P2b): in scope, last; India's
  messages, lookup, refunds and onboarding landed (P1a), Brazil's
  messages (P1b), the payment templates and webhooks (P1c), India's
  checkout button templates, their checkout endpoint and the
  third-party validation (P1d), and the service's payment routes (P2);
  the service's route for the checkout endpoint's link is next (P2b).

## How to keep this true

- A pull request that changes a capability updates its row here in the
  same PR, with the symbol that now does it, and its category in
  [categories.md](../categories.md) and its row in [coverage.md](../coverage.md)
  when their status moves. A row says done only when the code shows it;
  when in doubt it says unverified.
- A new capability gets the next free row number, in the section it
  belongs to (numbers never move), and the counts at the top are
  recounted.
- When a page marked (nm) reaches the mirror, read it: drop the mark,
  and correct the row if the page says otherwise.
- The PR description says what happened to this table, as it does for
  the docs and skills (CONTRIBUTING.md § Docs and skills parity).
