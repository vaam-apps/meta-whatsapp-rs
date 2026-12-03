# Production: retention on Postgres

Part of [Production](../production.md).

## 8. Retention and erasure on Postgres

The Postgres store deletes for real: `purge_before`, `apply_retention`,
`trim_conversations` and `erase_all` run `DELETE`s (and, for a group message under
`ErasureMode::Redact`, an `UPDATE` that overwrites its content). What a
deletion leaves behind is Postgres's, and yours to handle
([cms-inbox.md § 8](../cms-inbox/erasure.md#8-erasing-a-customer-and-retention)
says what the store itself does not reach):

- **Dead rows.** A deleted or overwritten row stays on disk, with its
  index entries (BSUIDs, phone numbers, message ids), until (auto)vacuum
  reclaims it, and freed space keeps its bytes until it is reused. Run
  `VACUUM` on `wa_messages`, `wa_conversations`, `wa_window_events`,
  `wa_thread_owners`, `wa_synced_contacts` and `wa_identity_links` after
  erasures; when you need a guarantee that the bytes are gone, rewrite
  them with `VACUUM FULL` (an `ACCESS EXCLUSIVE` lock: the inbox waits)
  or `pg_repack` (online).
- **Copies.** Backups, WAL archives (point-in-time recovery), streaming
  and logical replicas, and change-data-capture or ETL consumers of
  these tables keep what was deleted until their own retention drops it:
  that retention bounds how long an erased customer survives. A CDC
  consumer must apply the deletes, and a redaction's updates, downstream.
- **Restores bring erased customers back.** Keep an erasure journal
  outside the database you restore: per erasure, the time and an HMAC,
  under a key of your own from your secret manager, of
  `phone_number_id|contact` for each identity erased: it names nobody
  in clear. After any restore, and before the inbox serves again, replay
  it: compute the same HMAC over every identity the restored tables hold
  (the business number with each conversation's and synced contact's
  `contact`, each link's two identities, each message's `sender`) and
  `erase_all` the ones the journal lists.
- **Server logs.** With `log_min_duration_statement`, `log_statement` or
  `auto_explain` on, Postgres logs a statement's bound parameters in
  full (message text, names, BSUIDs; a large history chunk is the
  likeliest slow statement). Set `log_parameter_max_length = 0` for the
  application's role (a superuser runs
  `ALTER ROLE <role> SET log_parameter_max_length = 0`), and keep
  `log_parameter_max_length_on_error` at its default, 0.
- **Keep the dedup markers.** `DedupGuard` keeps a hashed marker per
  webhook event (`wa.webhook.dedup`) for 7 days and an hour; while it
  exists, Meta's redelivery of an event already delivered is dropped
  instead of recording the erased customer's message again. Never purge
  them as part of an erasure. What arrives after the erasure is recorded
  as any new event is (a late revoke's tombstone, an echo, a history
  chunk, an address book sync), so **erase again once Meta's 7-day
  redelivery window has passed.**

The procedure, per erasure request:

1. Collect every identity: `Inbox::identities(&key)` on each of the
   merchant's numbers, and the ones you hold yourself (the phone number
   the customer gave you, a BSUID in your CRM).
2. `Inbox::erase_all(&identities)` on each of the merchant's numbers,
   behind your ownership check of the number (an `Inbox` is bound to
   one number and refuses another's keys). Their group messages are
   redacted and keep their ids (a `wamid` encodes the phone number)
   unless the store deletes them (`ErasureMode::Delete`).
3. Delete your own copies (downloaded media, exports, SSE clients'
   caches), the service's outbox rows (its erasure route,
   `POST /v1/numbers/{pn}/erasures`, since roadmap M2f, does steps 1
   and 2 on the service's database for the tenant's own rows, and
   journals them; it leaves the number's operator-only rows to the
   outbox's retention, and refuses a number moved from another tenant,
   `409 erasure_crosses_binding`, where step 2 through the library is
   the operator's) and your dead
   letters for that customer: `meta_whatsapp_rs::erasure::Eraser` with
   `with_dead_letters` does step 2 and the dead letters together (L21a;
   [webhooks.md § 9](../webhooks/dead-letters.md#9-dead-letters)). A dead letter is kept
   14 days by default (`DeadLetters::with_max_age`): list that retention
   with the inbox's.
4. Delete the customer from Meta's contact book:
   `client.phone_number(pnid).delete_contact_book_entry(&bsuid)` for
   each of their BSUIDs, with the merchant's own client (`with_token`)
   on one of their numbers. The book is the business portfolio's: one
   number of the portfolio the BSUID belongs to will do, and the entry
   goes for every number of that portfolio, unlike steps 1 and 2, which
   stay on each number. Use the identities step 1 collected: step 2
   removed the contacts and links that connect them, so
   `Inbox::identities` now returns only the key it is given, and a loop
   over that misses the customer's other BSUIDs (every one, from a phone
   number's key) without an error. They mix contact keys, phone
   numbers, BSUIDs and parent BSUIDs, and the call refuses anything but
   a standard BSUID with `Error::Validation` (kind `InvalidParameter`),
   before any request: keep the BSUIDs with `UserId::is_bsuid`, skip the
   rest, and never abort the procedure on one of them (note a failure
   from Meta and try that BSUID again later; steps 5 and 6 still run).
   It cannot be undone, and it answers whether an entry existed: `false`
   when there was none, so a repeat is harmless. Meta may still show the
   phone number: a business number that exchanged a message or call with
   it in the last 30 days keeps getting it in its webhooks (the page's
   rule is per number), and any new interaction records the entry again.
5. Journal the erasure (above).
6. Erase again after 7 days (steps 1 and 2; step 4 again too if the
   customer interacted since, a repeat that answers `false` otherwise).
