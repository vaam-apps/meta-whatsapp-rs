# CMS inbox: storage, pipeline and authentication

Part of [CMS inbox: merchants chat with their customers](../cms-inbox.md).

## 1. Storage: Postgres and migrations

```rust
use std::sync::Arc;
use meta_whatsapp_rs::adapters::store::postgres::{self, PostgresConversationStore, PostgresKvStore, sqlx};
use meta_whatsapp_rs::prelude::*;

let pool = sqlx::PgPool::connect(&database_url).await?;
postgres::migrate(&pool).await?; // idempotent; safe from several instances at boot
let kv: Arc<dyn KvStore> = Arc::new(PostgresKvStore::new(pool.clone())); // vault, dedup, signup sessions
let conversations: Arc<dyn ConversationStore> = Arc::new(PostgresConversationStore::new(pool));
```

- Tables start with `wa_` and land in the first schema of the connection's
  `search_path`; the migration history is `wa_sqlx_migrations`, apart from
  your application's own. For another prefix:
  `TablePrefix::new("cms_wa_")?`, `postgres::migrate_with_prefix` and the
  stores' `with_prefix`.
- Record expiry (vault, dedup, OTP, signup sessions) uses the **database
  server's** clock: keep it on NTP.
- Call `PostgresKvStore::purge_expired()` periodically (dedup markers add a
  row per event).
- **Message content keeps U+0000.** `InboxSink` (and `Inbox::send`, for
  your replies) records the text, kind, payload and status error exactly
  as sent, and the Postgres store keeps them: `kind_utf8`, `text_utf8`
  and `wa_conversations.last_text_utf8` are `BYTEA` (the UTF-8 bytes),
  `payload_json` and `error_json` are `json`. Your UI gets the NUL back:
  render or strip it there. If you query these tables yourself, decode the
  `*_utf8` columns as UTF-8 in your application and search on bytes
  (`position(convert_to($1, 'UTF8') IN text_utf8) > 0`): `convert_from`
  fails on a row holding a NUL, and that one row fails the whole
  statement. Never index or extract payload fields in SQL: `->`, `->>`, a
  cast to `jsonb` and every `jsonb` operator fail on a document holding a
  NUL anywhere (an index on one would fail the insert, and the webhook
  with it), and `json` has no equality, so `=`, `DISTINCT`, `GROUP BY` and
  `UNION` on it fail on every row. Meta-assigned ids (the message id, the
  contact, the phone number id) stay `TEXT`: the Postgres store refuses a
  NUL there (Meta never assigns one; a history item with one is skipped).
  The rest is in the `meta_whatsapp_adapters::store::postgres` docs.
- **Upgrading a database written before lossless content** is a one-way
  schema change (migration 3): back up first (a rollback is a restore,
  which loses what was recorded since), stop the older instances that
  write to the inbox tables, drop your own objects on the content columns
  (the migration refuses to run under an index or constraint on the
  payload, and a trigger that names an old column would fail every
  insert), then run `migrate` once from a one-off job before starting the
  new revision. The ordered steps and timings:
  [production.md](../production/go-live.md#7-before-going-live); the pre-flight
  query that lists your objects: the `meta_whatsapp_adapters::store::postgres` docs.
  Existing rows keep their content: a NUL an older revision stored as
  U+FFFD stays U+FFFD.
- A message id is stored once per store: if the same id ever arrives on two
  of your business numbers (e.g. a group both are in), it is kept only under
  the first conversation that recorded it
  ([open question](../../open-questions/cms-inbox.md#cms-inbox) 33).
- `MemoryConversationStore` is for tests and demos.
  `SqliteConversationStore` (feature `sqlite`) keeps the inbox in a file
  for one process on one machine, and `RedisConversationStore` (feature
  `redis`) in a Redis run with persistence and `noeviction` (a store's
  whole inbox on one shard); both pass the same conformance suite
  (roadmap L8).
- Migration 4 (roadmap L5) adds `wa_window_events`, `wa_thread_owners`,
  `wa_synced_contacts` and `wa_identity_links`, a `sender` column on
  `wa_messages` (section 8) and three indexes. It changes no existing
  column, but it back-fills the sender of the inbound messages already
  stored, and writes to `wa_messages` and `wa_conversations` wait while
  it runs: on a large inbox, run `migrate` once from a one-off job. Once
  it has run, an older revision's `migrate` refuses the database:
  upgrade every instance that migrates at startup.

## 2. Wire the pipeline

```rust
use meta_whatsapp_rs::adapters::sink::{BroadcastSink, FanoutSink};

let (live, _) = tokio::sync::broadcast::channel::<Arc<WebhookEvent>>(1024); // one shared copy per event
let sink = FanoutSink::new()
    .with(InboxSink::new(conversations.clone()))       // persists; its failure → 500 → Meta retries
    .with(BroadcastSink::from_sender(live.clone()));   // live view; best effort, never fails
let handler = WebhookHandler::builder(verifier, verify_token, Arc::new(sink))
    .dedup(DedupGuard::new(kv.clone()))
    .build();
handler.check()?; // a blank verify token stops the boot
let webhook = meta_whatsapp_rs::webhooks::router(Arc::new(handler)); // public: Meta authenticates by signature
```

`InboxSink` records inbound messages, status updates, and the coexistence
echoes and history ([below](erasure.md#coexistence-the-merchant-also-uses-the-whatsapp-business-app));
the calls and standby messages that reopen the reply window
([section 5](window.md#5-the-24-hour-window-in-the-ui)); thread ownership under
Conversation Routing ([below](routing.md#conversation-routing-who-owns-the-thread));
and the links between a customer's identities
([section 8](erasure.md#8-erasing-a-customer-and-retention)). It ignores every other
event. It is idempotent on its own (known message ids, window events and
links, and statuses that do not move a message forward are ignored); the
dedup guard saves it the work. To record calls, standby copies,
handovers or identity links your own way, switch that kind off
(`InboxSink::with_recording(RecordingSwitches::ALL.handovers(false))`,
likewise `calls`, `standby`, `identity_links`): the sink records nothing
of it and everything else as before, and your own sink records it
through the same `ConversationStore` methods, with the inbox's public
rules if you want them (`inbox::call_window`, `inbox::call_key`,
`inbox::call_status_key`, `inbox::handover_key`). A status or a revoke only changes a message of the business
number it arrived on: `ConversationStore::update_status` takes the
`phone_number_id` first, and a store of your own must match on it too
(`meta_whatsapp_rs::adapters::store::conversation_conformance::run` checks it).

## 3. Authenticate every inbox route

The inbox routes read and answer customers' messages: they sit behind your
own authentication, and **every** request checks that the signed-in
merchant owns the phone number in the path, *before* the token vault is
read (its tokens belong to every merchant). `Inbox` only checks that a
conversation belongs to its number, not to your tenant.

```rust
use time::OffsetDateTime;
use meta_whatsapp_rs::client::embedded_signup::TokenVault;

pub enum Access { Granted(Inbox), NotConnected, Forbidden, Reconnect }

pub async fn inbox_for(
    client: &Client, vault: &TokenVault, conversations: Arc<dyn ConversationStore>,
    merchant_id: &str, // from your session
    phone_number_id: &str, // from the path
) -> meta_whatsapp_rs::Result<Access> {
    // A phone number id is digits (`PhoneNumberId::new` checks): no tenant owns anything else.
    let Ok(number) = PhoneNumberId::new(phone_number_id) else { return Ok(Access::Forbidden) };
    if !merchant_owns_number(merchant_id, &number).await { // your tenant ↔ phone number table
        return Ok(Access::Forbidden);
    }
    let Some(stored) = vault.get_by_phone_number(&number).await? else { return Ok(Access::NotConnected) };
    if stored.is_expired(OffsetDateTime::now_utc()) {
        return Ok(Access::Reconnect); // the merchant runs Embedded Signup again
    }
    Ok(Access::Granted(Inbox::new(client.with_token(stored.token), number, conversations)))
}
```

Fill the tenant ↔ phone number table from `Onboarded::phone_number_ids`
when Embedded Signup finishes. Build an `Inbox` per request; it is cheap
(the client is shared).

## 4. Conversations and history

```rust
let page = inbox.conversations(None, 50).await?; // newest activity first
let next = page.last().map(|c| (c.last_message_at, c.key.contact.clone()));
let more = inbox.conversations(next, 50).await?;

let key = inbox.key(contact); // `contact` of a ConversationSummary or StoredMessage
let messages = inbox.history(&key, None, 50).await?; // newest first
let older = messages.last().map(|m| (m.timestamp, m.id.clone()));
```

- Cursors are exclusive: no repeats, no gaps.
- A conversation is one business number plus one contact. The contact is
  the group id for group messages, else the customer's business-scoped user
  id (BSUID, e.g. `US.1349…`), else the `wa_id` (digits, no `+`).
- `ConversationSummary.unread` counts inbound messages since the last
  `inbox.mark_read(&key)`; synced coexistence history never counts
  ([below](erasure.md#coexistence-the-merchant-also-uses-the-whatsapp-business-app)).
- `StoredMessage.payload` keeps the webhook's message JSON (media ids
  included); `text` is a plain preview. Download media while the id is valid
  (7 days for ids from webhooks):
  `client.media(number).download_bytes(&media_id, 16 * 1024 * 1024)` checks
  the SHA-256 Meta reports.
