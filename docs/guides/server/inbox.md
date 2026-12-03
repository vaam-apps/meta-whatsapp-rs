# Service: The inbox and erasure

Part of [Run the service: meta-whatsapp-server](../server.md).

## The inbox

What the service received for a tenant's number, read and answered over
HTTP (scope `inbox`; roadmaps M2a and M2g). The inbox is the one the webhook
pipeline records into: a customer's message is there once Meta's
delivery is answered.

| Route | Does |
| --- | --- |
| `GET /v1/numbers/{pn}/conversations` | the number's conversations, most recent activity first: `contact` (the customer's BSUID, else their `wa_id`, else a group's id), `last_message_at`, `last_inbound_at`, `last_text`, `unread`, `window` (as the window route answers it) |
| `GET /v1/numbers/{pn}/conversations/{contact}/messages` | one conversation's history, newest first: `id`, `direction`, `kind`, `text`, `payload` (the message as Meta sent it, or as it was sent), `status`, `timestamp`, `status_at`, `error` |
| `GET /v1/numbers/{pn}/conversations/{contact}/window` | the conversation's 24-hour window: `open` (whether a free-form reply would go to Meta now) and `closes_at` (when the window the customer opened closes or closed; `null`: templates only) |
| `POST /v1/numbers/{pn}/conversations/{contact}/messages` | a reply to the conversation's contact: a message's content as `POST /v1/numbers/{pn}/messages` takes it, without `to`; `202` with `message_id`, recorded `accepted` until its status events move it on |
| `POST /v1/numbers/{pn}/conversations/{contact}/read` | the merchant read the conversation: `unread` back to 0; with `{"notify_customer": true}`, the latest message the customer sent is marked read on Meta first (the blue ticks); `204` |
| `GET /v1/numbers/{pn}/messages/{message_id}` | one message of the number's inbox, by id: `{contact, message}`, `message` as the history answers it; `404` for an id the number has none of |

```bash
curl -sS "$WA_SERVER/v1/numbers/106540352242922/conversations?limit=20" -H "Authorization: Bearer $KEY"
curl -sS -X POST "$WA_SERVER/v1/numbers/106540352242922/conversations/US.13491208655302741918/messages" \
  -H "Authorization: Bearer $KEY" -H "Idempotency-Key: ticket-881:reply-1" \
  -H "Content-Type: application/json" -d '{"type": "text", "text": {"body": "It ships tomorrow."}}'
curl -sS -X POST "$WA_SERVER/v1/numbers/106540352242922/conversations/US.13491208655302741918/read" \
  -H "Authorization: Bearer $KEY" -H "Idempotency-Key: ticket-881:read-1" \
  -H "Content-Type: application/json" -d '{"notify_customer": true}'
```

- Lists take `limit` (1 to 100, 50 by default) and `cursor`, and answer
  `next_cursor` (`null` on the last page), like every list but
  `GET /v1/events`. Percent-encode the contact in a path.
- **A reply is checked first**, through the library's `Inbox::reply`,
  and refused with nothing sent (`409`, `may_have_been_sent: false`):
  free-form content outside the 24-hour window (which counts the
  customer's calls and their messages seen in standby) is
  `customer_service_window_closed`; a service message while another app
  owns the thread under Conversation Routing (a `control_taken` the inbox
  recorded, or a standby copy of the customer's message) is
  `thread_owned_elsewhere`. You poll the events these come from too
  (`thread_control_changed`, `standby_observed`: roadmap M2d), so a UI
  can tell its user why. A template is exempt from both,
  and so is a Direct Send `utility` or `authentication` reply (Meta
  sends it as a template); a `service` one is free-form. Every type a
  send takes, a reply takes ([Send messages](send-messages.md#send-messages)), a `pin`
  in a group's conversation only (another is `422` on `contact`); a
  Flow or a catalog named by id is checked after the window, so a reply
  the window refuses asks Meta nothing.
  `WA_SERVER_INBOX_REPLY_CHECKS` turns a check off per number; Meta then
  decides (`131047`, `131070`). A reply takes an `Idempotency-Key`, as a
  send does, and its rate class is the writes'.
- **The window route runs those checks with nothing sent**: `open` is
  `true` exactly when a free-form reply would go to Meta now, so a UI
  choosing between the composer and a template picker never disagrees
  with the reply's `409`. `closes_at` is the window as recorded; it can be
  past while `open` is true (a handover to your app, or the window check
  turned off for the number) and ahead while it is false (another app
  owns the thread). The list carries the same `window` for each
  conversation, at a few reads of the inbox each.
- **The read route** resets `unread` and, with `notify_customer`, sends
  Meta one read receipt with the number's token, for the latest message
  the customer sent (Meta marks the earlier ones of a one-to-one
  conversation with it; in a group it marks only that one). No receipt
  goes for a message older than Meta's 30 days; the count is reset all the
  same. A receipt Meta refuses answers its error and resets nothing, and
  so does one Meta answers after the number moved (`503`). It
  takes an `Idempotency-Key`: a repeat with the same key and body gets
  the kept answer and sends no second receipt, unless the first was
  answered `503 storage_unavailable` (the receipt went, the reset
  failed), whose key is released, so its repeat sends the receipt again.
  A `504 timeout` is kept: the count is unchanged, and a new key resets
  it (and sends the receipt again). Its rate class is the writes'; the
  window and a message by id are reads.
- **A number that moved to the tenant from another one shows nothing
  from before its binding** (design D10: hidden, never purged): no
  conversation whose latest message is older, no message dated before
  the binding began, and a conversation's `last_inbound_at` and `unread`
  only when the customer wrote since. A number no other tenant held
  shows all of it, a coexistence history synced from before the binding
  included. The cut follows both the WABA's move record (roadmap S2b)
  and the number's own (roadmap M2h): a number Meta migrated from
  another tenant's WABA to one of yours, neither WABA moving, also shows
  nothing from before it came under you. A number bound before this
  release (Postgres migration 5) has no move record and is treated as
  moved, its cut at its WABA's binding. `unread` counts only the
  customer's messages since the cut. A free-form reply on such a number
  needs a window the customer opened since the cut (a message, a call):
  one the previous holder's customer opened is
  `409 customer_service_window_closed`, nothing sent; send a template to
  start the conversation. On such a number the window route shows no
  window the previous holder's customer opened (`open: false`,
  `closes_at: null`), a message by id dated before the cut is `404` like a
  missing one, and the read route sends no receipt for one.
- Reads answer `409 reconnect_required` or `number_not_connected` for a
  number whose token does not work, as every number route does.

## Erasing a customer

One route erases a customer on one of the tenant's numbers, from the
service's inbox and its event outbox (scope `erasure`; roadmap M2f). It
is irreversible, and it runs only when you call it: which erasure
requests to honour, and when, is your decision (design D10, "Legal
acts"); the service never erases on its own.

```bash
curl -sS -X POST "$WA_SERVER/v1/numbers/106540352242922/erasures" \
  -H "Authorization: Bearer $ERASURE_KEY" -H "Content-Type: application/json" \
  -d '{"confirm": "106540352242922", "contacts": ["US.13491208655302741918", "16505551234"]}'
# {"erasure_id": "era_…", "phone_number_id": "106540352242922", "erased_at": "2026-11-02T09:30:00Z"}
```

- **`contacts`** are the person's identities on the number, as the inbox
  names a conversation's contact: their BSUIDs and `wa_id`s (digits, no
  `+`), 1 to 16, the ones you hold yourself included. The service adds
  every identity its inbox connects to them on the number (the identity
  links the webhooks recorded: a phone number to its BSUID, a BSUID
  change), then erases them all. `confirm` is the path's number again.
  The identities travel in the body only, never in a path (an ingress
  logs paths).
- **What goes**: their conversations, messages, window events, thread
  ownership, synced contacts and identity links on the number; their
  messages in groups redacted (the library's `erase_all`, design D31);
  and every event of the tenant on the number whose data names one of
  them (`wa_server_events`, by its `contacts` column: whole events, so a
  history chunk or a group update that also names others goes too; `GET
  /v1/events` skips the gap, nothing is renumbered). Never an
  operator-only event of the number: those are the operator's (design
  D89).
- **The answer says nothing of what was found**: the same `200` whether
  the person was known or not, so a repeat is harmless (it erases
  nothing more). No `Idempotency-Key`: there is nothing to replay.
- **The journal**: before anything is deleted, the service writes one
  entry (target `erasure_journal` in its logs, `info`): `erasure_id`,
  `at`, `tenant`, `phone_number_id` and `identities`, the hex
  HMAC-SHA256 of `<phone_number_id>|<contact>` under
  `WA_SERVER_ERASURE_KEY` for each identity erased, comma-separated. No
  identity in clear. Ship that target to a store outside the database
  you back up: after a restore, compute the same HMAC over every
  identity the restored tables hold and erase again the ones an entry
  lists ([production.md § 8](../production/retention.md#8-retention-and-erasure-on-postgres)).
  A journal that cannot be written stops the erasure (`503`, nothing
  deleted).
- **The audit event** (`customer_erased`, target `audit`) names the key,
  the tenant, the WABA, the number, the erasure's id and what each store
  deleted, by count; never the person.
- **Refusals**: another tenant's number is `404` (it does not exist for
  you), a key without the scope `403 forbidden`, a wrong `confirm` or bad
  `contacts` `422`, no `WA_SERVER_ERASURE_KEY` `409
  erasure_not_configured`, a number that came to you from another tenant
  `409 erasure_crosses_binding` (below), a number whose token lapsed
  `409 reconnect_required` (the whole authorization order runs, as on
  the inbox's routes), a number that moved while it was erased `503`
  (repeat it). Nothing is erased on any refusal. Its rate class is the
  writes'.
- **What it does not reach**: the person on your other numbers (erase on
  each), the number's operator-only events and another tenant's (a
  previous holder of the number keeps its own: both go with the outbox's
  retention, `WA_SERVER_OUTBOX_RETENTION`), events recorded before
  migration 8, a body the library could not parse, the person quoted in
  someone else's message, the 24-hour idempotency answers of sends to
  them (`WA_SERVER_IDEMPOTENCY_TTL`), the webhook dedup markers (keyed
  hashes: keep them), what live streams already delivered, Meta's
  contact book (the library's `delete_contact_book_entry`). What arrives
  after the erasure is recorded again: erase again once Meta's 7-day
  redelivery window has passed.
- **A number that came to you from another tenant** (its WABA moved, or
  Meta migrated the number from another tenant's WABA) is refused whole:
  `409 erasure_crosses_binding`, nothing erased, no journal entry. The
  inbox is kept by number, and your reads stop at your binding's start
  (design D10), but the library's erasure takes no time bound, so it
  would also delete the previous holder's hidden records of the person
  (design D90). Ask the operator: they can erase on the number through
  the library. Whether the service may reach those records is the
  owner's open choice (roadmap § Owner touchpoints).
