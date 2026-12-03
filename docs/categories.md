# Meta platform categories: what we implement

The areas of Meta's WhatsApp Business Platform, grouped as Meta groups
its docs (the directory tree of its documentation), and what
meta-whatsapp-rs implements in each: in the library, and in the service
(`meta-whatsapp-server`).
Verified against `main` at b6fc893 (PR #20) on 2026-09-26, category 40
again when the bot framework (roadmap B1) landed, category 39 again when
the service's core was extracted (roadmap S1), categories 18 and 30
again with the `ConversationStore` port change (roadmap L5), categories
20, 21, 24 and 34 again with the phone number calls (roadmap L9),
categories 33 and 40 when paced broadcast (B2) landed, category 19 again
with S2's security review, category 24 again with the parent BSUID
accounts API (roadmap L10a), category 32 again with the Messaging Account
a send bills (roadmap L16a), category 20 again with the number settings
L9 left (roadmap L26), category 39 again when the service was composed
from the bundle alone (roadmap S4), category 14 again with the catalog
and product reads (roadmap L17), category 11 again with the typed Flow
JSON builder (roadmap L18), category 12 again with call recording and
transcription (roadmap L14), categories 23, 28, 31, 36 and 37 again with
WABA administration (roadmap L10b), category 18 again with the thread
control API (roadmap L15), categories 16 and 17 with max price and
welcome message sequences (roadmap L13), categories 37 and 40 again with
durable scheduling (roadmap B3), category 5's notes with media
conversion (roadmap L19), and again with stickers and image resizing
(roadmap L19b) and animated stickers (roadmap L19c), categories 30 and
39 again with the message and contact
stores (roadmap L8), category 40 again with retention and auto-delete
(roadmap B4), categories 19 and 39 again with the routing after a move
and the bind generation (roadmap S2b), category 18 again with the
Routing Roles API (roadmap L15a), categories 39 and 40 again with
the inbox routes (roadmap M2a), category 15 again with India's checkout
button templates and the third party validation (roadmap P1d), categories
20 and 35 again with registration and the PIN (roadmap M3d), categories
16, 18 and 19 again with the reviewed event types and the service's
number events (roadmap M2d), categories 2, 4, 10, 11, 14 and 24 again
with the send union's other types (roadmap M5a), categories 19 and 39 again with webhooks
out (roadmap M2c), categories 6, 7 and 8 again with a template's life
after its creation (roadmap M5b), categories 14 and 25-27 again with commerce, QR codes, analytics and the block list (roadmap M5g), categories 16 and 17 again with the Marketing Messages API, max price and welcome message sequences (roadmap M5h), categories 20, 21, 24, 34 and 35 again with the number settings (roadmap M5c3). The
per-feature detail is in [coverage.md](coverage.md) (the linked rows);
the capability-level comparison with Zaileys is in [parity.md](parity.md)
(the rows named); the plan is [roadmap.md](roadmap.md).

## Where we stand

| 40 categories | done | partial | gap |
| --- | --- | --- | --- |
| Library | 35 | 5 | 0 |
| Service | 23 | 14 | 3 |

35 categories follow Meta's grouping, 2 are APIs Meta documents
by reference only (36, 37), and 3 are our own (38–40).

## How to read the table

- **Status** is `library / service`: **done**; **partial**, when a
  documented part of the category is missing (the notes say which) or
  the service carries only part of it; **gap**, when nothing is built
  yet. A side is done only when every parity row the category cites is
  done there, and a gap only when every one is a gap (n/a rows aside).
  The [roadmap](roadmap.md) items that bring the service's part are in
  parentheses: those of the cited rows. There is no n/a here: a part
  parity marks n/a is named in the notes.
- **Meta docs area**: paths relative to
  `https://developers.facebook.com/documentation/business-messaging/whatsapp/`;
  **(nm)** marks a page the mirror cannot fetch, as in
  [parity.md](parity/reading.md#how-to-read-the-table).
- **Coverage rows** link to the rows of [coverage.md](coverage.md); every
  one of its rows 1–34 appears at least once.

## The table

The table is on these pages:

- [Categories 1 to 15](categories/01-15.md)
- [Categories 16 to 29](categories/16-29.md)
- [Categories 30 to 40](categories/30-40.md)

## How to keep this true

A pull request that moves a category's status updates its row here in
the same PR, with its parity rows and coverage rows (see
[parity.md § How to keep this true](parity/plan.md#how-to-keep-this-true)).
A new area Meta adds to its docs gets the next free number.
