# Parity: Zaileys, Meta's Cloud API and meta-whatsapp-rs

Verified against `main` at b6fc893 (PR #20) on 2026-09-26; row 140 again with the Messaging Account a service send names (roadmap M5c5), against its code and tests and Meta's `account-model-evolution/messaging` page of 2026-11-06; rows 74, 75, 107, 134 and 135 again with the calling routes (roadmap M5e), against their code and tests and Meta's `calling`, `calling/call-settings`, `calling/user-initiated-calls`, `calling/business-initiated-calls`, `calling/user-call-permissions`, `calling/call-recording`, `calling/call-transcription`, `calling-api` reference and `analytics` pages of 2026-11-06; rows 76, 77, 79 and 81 again with the group routes (roadmap M5f), against their code and tests and Meta's `groups/reference`, `groups/webhooks` and `analytics` pages of 2026-11-05; the service's cell of row 76 again with the group picture (roadmap M5f2), against its code and tests and Meta's `groups/reference` page ("Update group settings") of 2026-11-06; rows 17,
19 and 84–88 again when the bot framework (roadmap B1) landed, against
its code; the service's cells of rows 5, 6, 9, 33, 84, 91, 112 and 113
again when its core was extracted (roadmap S1), against the core's
code; rows 69, 91, 111 and 139 again with the `ConversationStore` port
change (roadmap L5), against its code; rows 89 and 92 when paced
broadcast (B2) landed, against its code; row 89 again with the broadcast API (roadmap M5k, slice 1), against its code and tests; rows 119 and 139 again when the
inbox began recording window events, thread ownership and identity links
(roadmap L7), against its code; rows 66, 129–133 and 151 again with the
phone number calls (roadmap L9), against their code, and row 156 added
for what L9 left (L26); the service's cell of row 9 again with S2's
security review, against its code; row 152 again with the parent BSUID
accounts API (roadmap L10a), against its code; row 140 again with the
Messaging Account a send bills (roadmap L16a), against its code and
Meta's account model evolution pages of 2026-10-26; the service's cell of
row 112 again when the port suites moved into the core (roadmap S3),
against its code, and again when the service was composed from the
bundle alone (roadmap S4), against its code and its tests; row 155 with app deep links on template URL buttons
(roadmap L24), against its code and the service's test; rows 101 and 153
with template archiving and template groups (roadmap L23), against its
code and Meta's pages of 2026-10-26 (§ Sources); row 156 with the number
settings L9 left (roadmap L26), against its code and Meta's pages of
2026-10-27 (§ Sources); row 103 with the catalog and product reads
(roadmap L17), against its code and Meta's Catalog API pages of
2026-10-27 (§ Sources); row 63 with the typed Flow JSON builder (roadmap
L18), against its code and Meta's Flows pages of 2026-10-28; row 135
with call recording and transcription (roadmap L14), against its code
and Meta's `calling/call-recording` and `calling/call-transcription`
pages of 2026-10-31; rows 144 and 145 with Multi-Partner Solutions and
migration intents (roadmap L12), against its code and Meta's
solution-provider pages of 2026-11-01; rows 90, 127 and 146–148 with WABA
administration (roadmap L10b), against its code and Meta's pages of
2026-11-01; row 139 again with the thread control API (roadmap
L15), against its code and Meta's `conversation-routing` pages of
2026-11-01; rows 137, 138 and 154 with max price, reach estimates and
welcome message sequences (roadmap L13), against its code and Meta's
marketing and CTWA pages of 2026-11-01; rows 89 and 90 with durable
scheduling (roadmap B3), against its code and Meta's
`templates/marketing-templates/per-user-limits` page of 2026-11-01; row 48 with media conversion (roadmap L19), against
its code and Meta's `business-phone-numbers/media` and
`messages/audio-messages` pages of 2026-11-01, and again with stickers
and image resizing (roadmap L19b), against its code and Meta's
`messages/sticker-messages` and `business-phone-numbers/media` pages of
2026-11-01, and again with animated stickers (roadmap L19c), against its
code and the same pages of 2026-11-01; row 91 with retention and
auto-delete (roadmap B4), against its code; row 117 with `llms.txt` and
the service's `doctor` (roadmap L22a), against their code and tests and
Meta's webhook pages of 2026-11-01 (§ Sources); row 6 with the
token-expiry signal (roadmap L11e), against its code and Meta's
`access-tokens` and `facebook-login/facebook-login-for-business` pages
of 2026-11-01, and again with the service's `token_expiring` event and
metric (roadmap M3e), against its code; rows 69, 110 and 111 with the message and contact stores
(roadmap L8), against its code and Meta's
`webhooks/reference/smb_app_state_sync` page of 2026-11-01; row 139 again with the Routing Roles API (roadmap
L15a), against its code and Meta's `conversation-routing/routing-roles`
page of 2026-11-01; row 117 again with the docs MCP server (roadmap L22b),
against its code and tests and the MCP specification of 2026-11-01
(§ Sources); row 122 with several WABAs in one signup (roadmap
L11b), against its code and Meta's `embedded-signup/implementation` and
`solution-providers/manage-accounts` pages of 2026-11-01; row 123 with pre-verified numbers (roadmap L11c),
against its code and Meta's `embedded-signup/pre-verified-numbers` and
pre-verified number reference pages of 2026-11-01; the service's cells of rows 91, 111 and 119
again with the inbox routes (roadmap M2a, with M2h), against their code and tests, and row 111's
again with the inbox's other routes (roadmap M2g), against their code and tests; rows 38 and 141 with the payment templates and webhooks
(roadmap P1c), against their code and tests and Meta's payments pages of
2026-11-01; the service's cell of row 98 with OTP and authentication templates (roadmap M3c), against its code and tests and Meta's `templates/authentication-templates` pages as the library's tests carry them; the service's cells of rows 38 and 141 again with the payment
routes (roadmap P2), against their code and tests and Meta's
`payments-in/onboarding-apis` and `payments-in/pg` pages of 2026-11-01; row 141 with India's checkout button templates, their
checkout endpoint and the third party validation (roadmap P1d), against
its code and tests and Meta's `payments-in/checkout-button-templates`,
`onboarding-apis` and `pg` pages of 2026-11-02.; the service's cells of rows 108 and 128 with registration and
the PIN (roadmap M3d), against their code and tests and Meta's
`business-phone-numbers/registration`, `two-step-verification` and
registration reference pages of 2026-11-02; the service's cell of row 45 with received media (roadmap M2e), against its code and tests and Meta's `reference/media/media-api` page of 2026-11-02; the service's cells of rows 120 and 142 with the Embedded Signup routes in both partner modes (roadmap M3a), against their code and tests and Meta's `webhooks/reference/account_update` page of 2026-11-02, the rest as the library's onboarding tests carry Meta's pages.; the service's cells of rows 84,
137 and 139 with the reviewed event types and the service's number
events (roadmap M2d), against their code and tests and Meta's
`webhooks/reference/standby`, `webhooks/reference/messaging-handovers`
and `marketing-messages/track-click-events` examples as the library's
fixtures carry them (the last page read again on 2026-11-02); the service's cells of rows 22, 29, 37, 51, 53, 56, 57, 59, 60 and 104 with the send union's other types (roadmap M5a), against their code and tests and Meta's Direct Send, carousel, catalog, calling, Flows, groups, location request, address and business-scoped user id pages of 2026-11-02; the
service's cell of row 10 with webhooks out (roadmap M2c), against its
code and tests, the Standard Webhooks specification and its libraries'
known-answer vectors of 2026-11-02; the service's cells of rows 136, 137, 138 and 154 with the Marketing Messages API, max price and welcome message sequences (roadmap M5h), against their code and tests and Meta's `marketing-messages` and `ctwa` pages of 2026-11-06; the service's cells of rows 71, 102, 103, 106 and 107 with commerce, QR codes, analytics and the block list (roadmap M5g), against their code and tests and Meta's `block-users`, `catalogs/set-commerce-settings`, `qr-codes` and `analytics` pages of 2026-11-05 as the tests carry them; the service's cells of rows 95, 96, 99, 100, 101 and 153 with a template's life after its creation (roadmap M5b), against their code and tests and Meta's template management, library, migration, comparison, pausing, archival, groups, time-to-live and tap-target pages and the marketing, utility and catalog template pages of 2026-11-02. The service's cells of rows 61 and 62 with Flows' management and data endpoint (roadmap M5d), against their code and tests and Meta's `flows/guides/flowsapi`, `flows/guides/lifecycle`, `flows/guides/implementingyourflowendpoint`, `flows/guides/healthmonitoring` and `flows/guides/whatsapp-business-encryption` pages of 2026-11-05. The service's cell of row 139 with conversation routing (roadmap M5l), against its code and tests and Meta's `conversation-routing/thread-control`, `conversation-routing/routing-roles` and `conversation-routing/overview` pages of 2026-11-06. Every cell
about us was
checked against the code: a cell that
says a thing is done names the symbol that does it, and what the service
(`meta-whatsapp-server`) does is read from its routes, not from its
design. The plan to close the gaps is [roadmap.md](roadmap.md); the Meta
platform categories are in [categories.md](categories.md); the
per-feature list is [coverage.md](coverage.md).

## Where we stand

**105 of the 132 counted rows are done on both sides.** Parity is not
reached.

| 132 counted rows | done | partial | gap | n/a (that side does not carry it) |
| --- | --- | --- | --- | --- |
| Library | 128 | 3 | 0 | 1 |
| Service | 106 | 17 | 8 | 1 |

- The table has 156 rows. 24 of them are not counted: they work only
  over WhatsApp Web ("n/a — unofficial protocol"). The counted rows'
  n/a column is a side that does not carry the capability at all: the
  library for row 115 (packaging), the service for row 63 (a Flow JSON
  builder).
- Each of the library's 3 partial or gap rows is cited by a
  [roadmap](roadmap.md) item. Each of the service's 25 names, in its
  status, the roadmap items that bring it; by family (a row can name
  two): M3 3, M4 2, M5 19, P 1 (payments: P2b).
- The largest gaps: the service routes for the modules the design once
  left "on demand" (M5), the inbox, live events and onboarding over HTTP
  (M2, M3), and the rest of the bot framework (section G: its commands,
  middleware, plugins, access lists and Markdown replies exist, B1, with
  subcommands and flags, B1b, paced broadcast, B2, rich replies, B1c,
  durable scheduling, B3, and retention and auto-delete, B4; over HTTP,
  M5k's broadcasts and declarative bot rules are in, and a time for a
  broadcast, a cap per chat and rich replies wait).

## The table

The table is on these pages, section by section:

- [A. Connection, credentials, accounts](parity/a-accounts.md)
- [B. Sending messages](parity/b-sending.md)
- [C. Media](parity/c-media.md)
- [D. Interactive messages and Flows](parity/d-interactive.md)
- [E. Profile, chats, contacts, calls](parity/e-profile-chats-calls.md)
- [F. Groups and channels](parity/f-groups-channels.md)
- [G. Bots and automation (framework features)](parity/g-bots.md)
- [H. Templates, commerce, numbers](parity/h-templates-commerce-numbers.md)
- [I. Data and production](parity/i-data-production.md)
- [J. Cloud API capabilities Zaileys does not offer, part 1 of 3](parity/j-cloud-api-only-1.md)
- [J. Cloud API capabilities Zaileys does not offer, part 2 of 3](parity/j-cloud-api-only-2.md)
- [J. Cloud API capabilities Zaileys does not offer, part 3 of 3](parity/j-cloud-api-only-3.md)

- [What parity means, how to read the table, and the sources](parity/reading.md)
- [The plan to parity, and how to keep this true](parity/plan.md)
