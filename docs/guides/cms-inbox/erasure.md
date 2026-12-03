# CMS inbox: erasure, retention and coexistence

Part of [CMS inbox: merchants chat with their customers](../cms-inbox.md).

## 8. Erasing a customer, and retention

A customer is stored under several keys on one number: a history thread
under their phone number, live messages under their BSUID, an earlier
BSUID after a number change. Erase the person, not one key: collect
their keys with `Inbox::identities`, then `Inbox::erase_all`, on each of
the merchant's numbers, behind section 3's ownership check (an `Inbox`
is bound to its number; `Inbox::erase` and `Inbox::identities` refuse
another number's key before the store is called, and a raw
`ConversationStore::erase_all` or `erase` trusts the number it is given,
so it must sit behind that check too).

```rust
let key = inbox.key(contact); // any of their keys on this number
let ids: Vec<String> = inbox.identities(&key).await?.into_iter().collect();
let erased = inbox.erase_all(&ids).await?; // `Erased`: counts only; log those, never the ids
```

If your webhook handler keeps dead letters
([webhooks.md § 9](../webhooks/dead-letters.md#9-dead-letters)), they hold the
customer's events too, in a store the conversation store cannot reach.
Erase both with the facade's `meta_whatsapp_rs::erasure::Eraser`, over
the same conversation store and dead-letter store, behind the same
ownership check (it trusts the number it is given):
`Eraser::new(conversations).with_dead_letters(dead_letters)`, then
`eraser.erase_all(&phone_number_id, &ids)`, whose `Erasure` counts both.

`identities` follows the synced address book contacts (a contact's key,
BSUID, parent BSUID and phone number are one person) and the identity
links (`ConversationStore::link_identity`), which `InboxSink` records:
a phone number to the BSUID an inbound message carries with it (so a
thread keyed by the phone number from before BSUIDs is found), a
previous BSUID to the current one and the update's phone number
(`wa_id`, when Meta shares it) to the current one (`user_id_update`),
and a number change's old identity to the new one (a `system` message),
never an empty value, a value with U+0000 or a value to itself, and
always on the business number the event arrived on. Add the identities you hold yourself (the phone number the
customer gave you). `erase_all` deletes, not hides, in one step:
every record under those keys (messages of every origin and revoke
tombstones, summaries, window events, thread ownership), the synced
contacts and identity links naming them, and the contact removals kept
under them. Their messages in a group (a conversation keyed by the
group) are matched by sender (the BSUID, else the phone number, of an
inbound message) and, by default, redacted in place: kind `erased`
(`StoredMessage::ERASED`), no text, `{}` as payload, no sender, so the
other participants' history keeps its shape; the group's preview never
keeps their text. `with_erasure_mode(ErasureMode::Delete)` on the store
deletes them instead (design D31). An erasure never crosses numbers: a
`wa_id` is the same on every number, and another number's records may
be another business's customers. Meta's contact book is the exception,
outside the store: it is kept per business portfolio, so deleting an
entry there reaches every number of the portfolio (below).

What the erasure does not reach, and what you do about it:

- **In the store**: the customer as quoted or shared in someone else's
  message (a reply's `context`, a contact card; a number-change `system`
  message under their old key names the new one, so erase both);
  identities nothing connects (a thread under a phone number the address
  book never showed you); when redacting, the ids of their group
  messages (Meta's `wamid` encodes the sender's phone number: choose
  `ErasureMode::Delete` if that must go too); and, in either mode, the
  tombstone a revoke of theirs left in a group when it arrived before
  its message (no content, no sender: the id alone). A phone number
  recycled by the operator connects its two owners: check what
  `identities` returns.
- **In Postgres**: dead rows and index entries until `VACUUM`, the WAL,
  replicas, change-data-capture consumers, backups, and statement logs
  ([production.md § 8](../production/retention.md#8-retention-and-erasure-on-postgres):
  vacuum, an erasure journal replayed after any restore,
  `log_parameter_max_length = 0`).
- **Outside the store**: the webhook dedup markers (hashed, 7 days: keep
  them, they stop Meta's redeliveries from recording the customer
  again), OTP challenges (hashed, expiring), what your sinks forwarded
  (the service's event outbox, whose tenant rows its erasure route
  reaches since roadmap M2f, but not its operator-only rows, and its
  24-hour idempotency answers, which it does not reach either;
  the webhook dead letters unless erased with `Eraser`, above, L21a; SSE
  clients), your own copies
  (media you downloaded, section 4), logs, and Meta's side (the
  business's contact book: `PhoneNumber::delete_contact_book_entry` for
  each BSUID, through the merchant's client (`with_token`) on any number
  of the portfolio the BSUID belongs to, and for every number of it,
  with the identities collected before the erasure (after it, the store
  connects none of them); they also hold phone numbers, contact keys
  and parent BSUIDs, which it refuses, so skip what `UserId::is_bsuid`
  rejects rather than abort; [production.md § 8](../production/retention.md#8-retention-and-erasure-on-postgres)
  says what it still leaves; the WhatsApp Business app under
  coexistence).
- **Afterwards**: what arrives after the erasure is recorded as any new
  event: a new message, an echo, a history chunk or address book sync
  not delivered yet, a late revoke (its tombstone holds the BSUID and the
  message id), a redelivery once its dedup marker expired. An erased
  tombstone frees its message id, so the revoked message, arriving
  later in a history chunk, is stored with its content. Erase again once
  Meta's 7-day redelivery window has passed.

Which erasure requests you must honour is your privacy obligations'
call (design D10); the full procedure is production.md's.

History is kept by default. `with_retention(Retention::days(90))` on
`PostgresConversationStore` (or `MemoryConversationStore`) sets the
store's retention, which `ConversationStore::apply_retention(now)`
applies: nothing purges on its own, so schedule it (daily is enough;
runs from several replicas at once take turns on Postgres, and an
erasure waits for a purge in progress). It deletes the messages, window
events and ownership records older than the cutoff, the removals of
synced contacts made before it (a removal is kept, its key and time
only, so that an older sync delivered late cannot undo it), and the
summary of a conversation whose latest message went (it holds that
message's preview); synced contacts and identity links stay (an erasure
follows them; a link outlives the retention on purpose, design D35: a
thread under the other identity can be newer than the link). For another policy (per tenant, or a number that leaves
your platform), call
`ConversationStore::purge_before(Some(&phone_number_id), cutoff)`
yourself.

To cap each conversation instead (or as well),
`ConversationStore::trim_conversations(Some(&phone_number_id), n)` keeps
each conversation's newest `n` rows (tombstones and redacted group
messages count) and deletes the others, and the summary of a
conversation whose latest message went (its newest rows all tombstones,
or `n` is 0), and with it the customer service window it holds, open or
not, until the customer's next message; window events, ownership records, contacts and links stay,
and a conversation keeping its latest message keeps its summary as it
was (its unread count may include deleted messages until `mark_read`).
An append at the same time is never lost on any of the in-tree stores:
on Postgres trims take turns with purges and erasures, on SQLite a trim
is one write transaction, and on Redis one script per conversation (at
most 1024 rows each, several for a conversation further over its cap). To run either on a schedule, the bot
framework's `RetentionPolicy` and `RetentionSweeper`
(`meta_whatsapp_rs::bot::retention`, feature `bot`;
[bots.md § 11](../bots/jobs.md#11-retention-and-auto-delete)) apply an age and a
cap together.

## Coexistence: the merchant also uses the WhatsApp Business app

`InboxSink` records both coexistence feeds, so the thread in your CMS
matches the one on the merchant's phone:

- **Echoes** (`MessageEchoed`, field `smb_message_echoes`: what the
  merchant sent from the app or a linked device) become outbound rows with
  status `Sent` in the customer's conversation (BSUID, else the phone
  number without `+`). An echoed revoke marks the original `Deleted` if
  the business sent it (a revoke never deletes a message of the other
  direction).
  Echoes open no customer service window, as on Meta's side.
- **History** (`HistorySynced`, field `history`, after
  `sync_smb_app_data(SmbSyncType::History)`): every synced message is
  recorded in its direction (from the business number: outbound, with the
  status Meta reports; otherwise inbound), under its own timestamp (at
  most 5 minutes past `InboxSink`'s clock: a phone with a wrong clock
  cannot pin a conversation to the top). Chunks may arrive in any order
  (one exception: a revoke in a chunk that arrives before the chunk
  carrying its message leaves a tombstone in the message's place, below)
  and be redelivered; nothing is stored twice, and each chunk is stored
  in one batch. A declined sync (error `2593109`) records nothing. One malformed
  item is skipped and logged by position, never failing the delivery.

A revoke (live, echoed or synced) that arrives before its message leaves
a tombstone under the message's id: a row of kind `revoked`
(`StoredMessage::REVOKED`, this crate's own kind), without text, with an
empty object (`{}`) as payload, `Deleted`, at the revoke's time. It is in
the conversation's history but never in its summary: it moves neither
the inbox order, the preview, the window nor the unread count, and a
conversation with nothing but a tombstone is not listed. The message then
never gets its content stored. A revoke that finds its message marks it
`Deleted` and keeps its text and payload, for the merchant's records (the
owner's decision, 2026-09-25), except that a media placeholder revoked
before its content arrived never gets that content.
A revoke matches the business number and the direction only, not the
conversation it arrived in (also decided on 2026-09-25): a message stored
under the customer's phone number (a history thread without a BSUID) is
deleted by a revoke keyed by their BSUID, and one stored before a BSUID
change by a revoke under the new one.

Synced history is part of the conversation (it can be its latest
message), but a synced *inbound* message neither opens the reply window
(`Inbox::window_is_open` stays closed: Meta opens no window for a message
sent before onboarding, and refuses a free-form reply with 131047) nor
counts as unread (the merchant read it in the app). The store records it
with `ConversationStore::append_synced`.

A media message arrives in the history as a `media_placeholder` without
its media; Meta sends the content (with the media id) in a later
`history` webhook, for media from the 14 days before onboarding. That
content replaces the placeholder's kind, text and payload
(`ConversationStore::fill_media_placeholder`); the row keeps the thread's
conversation, direction, status and timestamp. A placeholder revoked in
the meantime keeps no content. A content whose placeholder never arrived
becomes a row of its own.

Meta advises capturing large history webhooks and processing them
asynchronously; `InboxSink` records them while the request waits, so a
very large sync can take several of Meta's redeliveries to finish.
