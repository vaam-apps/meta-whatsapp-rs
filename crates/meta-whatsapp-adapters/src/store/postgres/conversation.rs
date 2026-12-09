//! [`ConversationStore`] on Postgres.
//!
//! Every statement is a file under
//! `crates/meta-whatsapp-adapters/sql/postgres/conversation/`, named after
//! the operation (embedded at compile time and rendered for the store's
//! [`TablePrefix`] once, when it is built), which says what it does and
//! binds. `purge_before` and `trim_conversations` call a function each,
//! `{prefix}conversation_purge_v1` and `{prefix}conversation_trim_v1`,
//! created by migration `0005`: one round trip, which takes the purge lock
//! and runs the statement in one transaction (see below).
//!
//! - Content keeps U+0000: `kind`, `text` and the summary's preview are
//!   `BYTEA` (their UTF-8 bytes), `payload` and `error` are `json` bound as
//!   JSON text (see the [module docs](super#content-keeps-u0000)). Ids,
//!   contacts and phone number ids are `TEXT COLLATE "C"`, and they alone
//!   (with the timestamps) order and match rows; the only comparison on
//!   content is `fill_media_placeholder`'s, of `kind_utf8` with the
//!   placeholder's bytes.
//! - `append` is a single statement: the message insert (`ON CONFLICT (id)
//!   DO NOTHING`) feeds the inbox-summary upsert through a data-modifying
//!   CTE, so a duplicate id changes nothing and the summary can never
//!   disagree with the history, without a client-side transaction.
//! - `append_synced` is one statement per batch: the messages travel as
//!   one array per column (`UNNEST`), duplicates within the batch are
//!   dropped (first wins), the insert is `ON CONFLICT (id) DO NOTHING`, and
//!   each touched conversation's summary is upserted once from its newest
//!   inserted row, without the inbound effects (`last_inbound_at`,
//!   `unread`). Nothing about a message's origin is stored: the summary is
//!   maintained when a row is written, so synced history needs no column.
//! - `revoke` first tries to store the tombstone (a message insert alone,
//!   `ON CONFLICT (id) DO NOTHING`: a tombstone is never part of the
//!   summary, and the primary key serializes it against a concurrent append
//!   of the message), and only when the id is taken runs the status
//!   compare-and-swap below, restricted to the revoke's direction. A
//!   separate statement, so it sees a row a concurrent append committed.
//! - `fill_media_placeholder` is one statement too: the content update of
//!   a row whose `kind` is still the placeholder and whose status is not
//!   `deleted` (a revoked placeholder never gets its content), and the
//!   preview of its conversation when it is the latest message. Two
//!   concurrent fills cannot both apply: the second finds the row no longer
//!   a placeholder, and a concurrent revoke either comes first (the fill
//!   finds it deleted) or marks the filled row deleted.
//! - `update_status` (and `revoke`) applies [`DeliveryStatus::supersedes`] — the rule lives
//!   in `meta-whatsapp-core`, not re-encoded in SQL — as a compare-and-swap on the
//!   stored status: read it, decide in Rust, then `UPDATE … WHERE status =
//!   <what we read>`. A concurrent update makes the swap miss and we re-read.
//!   Every successful update strictly raises the status rank, so the loop is
//!   bounded by the number of ranks. Both statements match `id` *and*
//!   `phone_number_id`, so an event of one business number never changes a
//!   row of another.
//! - `message` (the lookup) matches `id` *and* `phone_number_id` too, so it
//!   finds a message whether ids are unique per store (the primary key
//!   today) or per number (`OPEN_QUESTIONS.md` #33), and never another
//!   number's.
//! - Window events, thread owners and synced contacts live in tables of
//!   their own (migration `0004`), keyed by business number and contact
//!   (a window event by business number and id). `set_thread_owner` and
//!   `put_contact` are one upsert each whose update only applies when the
//!   stored record is not later (`ON CONFLICT … DO UPDATE … WHERE`), so
//!   the rule holds under concurrency without a read. `remove_contact` is
//!   the same upsert, of a row with `removed` set and nothing but the key
//!   and the removal's time (it replaces the contact, or takes its place
//!   when none is stored), so a late `add` older than it is refused;
//!   reads skip those rows. Identity links live in `wa_identity_links`,
//!   keyed by business number and their two identities (`link_identity`
//!   is an insert that ignores a conflict), and `identities` is one
//!   recursive query over the synced contacts and the links of one number.
//! - Every message insert also writes its sender
//!   ([`StoredMessage::sender`], computed in Rust: the payload is never
//!   read field by field in SQL, see the [module docs](super#content-keeps-u0000))
//!   to `wa_messages.sender`, indexed with the business number, which no
//!   read returns: it is what an erasure matches a person's group
//!   messages on. A row without one (migration `0004` could not read its
//!   payload, which holds U+0000, or an instance of the previous revision
//!   wrote it) gets it from the first erasure on its number: `erase_all`
//!   reads the payloads of its number's inbound rows without a sender
//!   (`wa_messages_unsent_idx`; tombstones and redacted rows aside),
//!   computes their sender in Rust and writes it, before it deletes.
//! - `erase_all` (and `erase`, its one-key case) and `purge_before` order
//!   themselves against the writers with
//!   two transaction-level advisory locks, in the two-key form (whose key
//!   space never meets the one-key locks of sqlx's `migrate` or of the
//!   service):
//!   - the **number lock**, `('wa_messages'::regclass::oid::int4,
//!     hashtext(<phone_number_id>))` under the default prefix (the class
//!     is the table's object id: each schema and prefix has its own): `append`
//!     and `append_synced` take it shared, first thing in their one
//!     statement (a batch takes each of its numbers', in order); `erase_all`
//!     takes it exclusive, then deletes in a second statement, whose
//!     snapshot so holds every append that took the lock before it, and
//!     no append can start meanwhile. Without it, an append that had
//!     written its message but not yet its conversation's summary when
//!     the erasure took its snapshot left the message behind, its summary
//!     deleted (the erasure waited for the summary row and deleted the
//!     appended version). An append that waits on the lock is recorded
//!     after the erasure, with a summary of its own. The cost: while an
//!     erasure deletes, appends to its business number wait (every
//!     contact's: the lock is per number, so that a history chunk takes one
//!     lock per number rather than one per contact).
//!   - the **purge lock**, `('wa_conversations'::regclass::oid::int4, 0)`:
//!     `purge_before` and `trim_conversations` take it exclusive,
//!     `erase_all` shared, before the number lock. Two purges, or a purge
//!     and an erasure (or a trim and either), would otherwise take the
//!     same rows' locks in the orders of their plans (the `ts` index
//!     oldest first, the conversation's index newest first, a sequential
//!     scan by position), and deadlock. Purges and trims run one at a
//!     time; erasures of different numbers beside each other.
//!
//!   Under both locks, `erase_all` first fills in the sender of the
//!   number's rows that have none (above), then deletes. The deletion
//!   itself is one statement over one snapshot: six `DELETE`s
//!   in data-modifying CTEs, the messages first (`contact = ANY($2)`; a
//!   synced contact on any of its four ids, a link on either side), then
//!   the person's messages in other conversations (`sender = ANY($2)` and
//!   a conversation not among the ids, so never a row the first `DELETE`
//!   takes), updated in place under [`ErasureMode::Redact`] or deleted
//!   under [`ErasureMode::Delete`], and last the summaries whose latest
//!   message that was: its preview cleared, or the summary rebuilt from
//!   the latest remaining row (never a tombstone), or deleted. Those
//!   messages are the number's, so its lock covers them too. The other
//!   writers take no advisory lock: `fill_media_placeholder` locks a
//!   message then its summary, the order the deletion's statements take
//!   them in, and the rest write one row. An instance of the revision
//!   before these locks does not take them: while one still appends, an
//!   erasure can leave a message without its summary, or miss a group
//!   message it records during the erasure (it writes no sender; one
//!   recorded before the erasure is filled in and reached): upgrade every
//!   instance. A message recorded while a
//!   purge runs is not waited for:
//!   one older than the cutoff (a late history chunk) may be kept, its
//!   summary purged, until the next purge.
//! - `purge_before`'s statement (in its function) is built the same way,
//!   and locks the summaries it deletes in key order first: the order `append_synced`
//!   updates a chunk's summaries in, so the two never deadlock.
//!   `wa_messages(ts)` and `wa_conversations(last_message_at)` are indexed
//!   for it (migration `0004`).
//! - `trim_conversations` is one statement too (in its function), under
//!   the purge lock: it ranks each conversation's rows newest first by `(ts, id)` (the
//!   history's order, on `messages_conversation_idx`, migration `0002`:
//!   no index of its own) and deletes those ranked beyond the cap, by id,
//!   so only rows of its snapshot: a message an append records meanwhile
//!   is never deleted by it. A summary goes when its latest message did,
//!   matched on `last_message_id` and locked (`FOR UPDATE`, in key order
//!   as the purge's) once every message is deleted, so it waits for an
//!   append updating the summary and reads it again: a summary the append
//!   moved to its newer message no longer matches, and stays. It takes no
//!   number lock (appends never wait for it), so a message older than the
//!   rows kept, recorded during the trim, may stay without its summary
//!   until the next trim, as for a purge. Its cost: each trim ranks every
//!   row of its scope, deleting or not (one number's range of the index,
//!   or, with `None`, the whole index), and holds the purge lock
//!   meanwhile, so purges, other trims and every number's erasures wait
//!   for it (appends do not). On a development machine, ranking a million
//!   rows took about a second, and deleting half of them four. On a large
//!   store, trim one number at a time (each its own transaction): a
//!   `meta_whatsapp_bot::retention::RetentionSweeper` given the numbers
//!   does.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use async_trait::async_trait;
use meta_whatsapp_core::error::StorageError;
use meta_whatsapp_core::ids::{AppId, MessageId, PhoneNumberId, UserId};
use meta_whatsapp_core::store::{
    ConversationKey, ConversationStore, ConversationSummary, DeliveryStatus, Direction, Erased,
    ErasureMode, IdentityLink, Purged, Retention, StoredContact, StoredMessage, ThreadOwner,
    ThreadOwnership, WindowEvent, WindowEventKind,
};
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, PgPool, Row};
use time::OffsetDateTime;

use super::{TablePrefix, backend, to_i64};

/// More compare-and-swap rounds than there are status ranks: reaching it
/// means something outside this adapter keeps rewriting the row.
const MAX_STATUS_ROUNDS: usize = 16;

/// `ConversationStore` over a Postgres pool. Cheap to clone.
///
/// Unread counts are by **arrival** (inbound messages appended since the
/// last `mark_read`; synced history never counts), like the in-memory
/// store. Timestamps are stored with microsecond precision.
///
/// Retention is kept by default; [`with_retention`](Self::with_retention)
/// sets what [`ConversationStore::apply_retention`] purges. Nothing purges
/// on its own: schedule `apply_retention` (and `trim_conversations`, for a
/// cap on each conversation's history). Runs from several replicas at
/// once are safe: purges and trims take turns (see the module docs), and
/// an erasure waits for one in progress. An erasure redacts an erased person's
/// messages in other conversations (a group's) by default;
/// [`with_erasure_mode`](Self::with_erasure_mode) deletes them instead.
#[derive(Clone)]
pub struct PostgresConversationStore {
    pool: PgPool,
    prefix: TablePrefix,
    sql: Arc<Sql>,
    retention: Retention,
    erasure_mode: ErasureMode,
}

impl fmt::Debug for PostgresConversationStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PostgresConversationStore")
            .field("prefix", &self.prefix)
            .field("retention", &self.retention)
            .field("erasure_mode", &self.erasure_mode)
            .finish_non_exhaustive()
    }
}

/// The statements, rendered once per store with its prefix. Each is a file
/// under `crates/meta-whatsapp-adapters/sql/postgres/conversation/`, named
/// after its field, which says what it does and binds.
struct Sql {
    append: Arc<str>,
    append_synced: Arc<str>,
    tombstone: Arc<str>,
    fill_placeholder: Arc<str>,
    status_get: Arc<str>,
    status_swap: Arc<str>,
    messages: Arc<str>,
    messages_before: Arc<str>,
    conversations: Arc<str>,
    conversations_before: Arc<str>,
    mark_read: Arc<str>,
    last_inbound_at: Arc<str>,
    message: Arc<str>,
    record_window_event: Arc<str>,
    window_events: Arc<str>,
    window_events_before: Arc<str>,
    set_thread_owner: Arc<str>,
    thread_owner: Arc<str>,
    put_contact: Arc<str>,
    remove_contact: Arc<str>,
    contact: Arc<str>,
    contacts: Arc<str>,
    contacts_after: Arc<str>,
    link_identity: Arc<str>,
    identity_links: Arc<str>,
    identities: Arc<str>,
    erase_lock_purge: Arc<str>,
    erase_lock_number: Arc<str>,
    unsent: Arc<str>,
    fill_senders: Arc<str>,
    erase_redacting: Arc<str>,
    erase_deleting: Arc<str>,
    purge_before: Arc<str>,
    trim_conversations: Arc<str>,
}

/// `include_str!` of a statement file under `sql/postgres/conversation/`.
macro_rules! statement {
    ($name:literal) => {
        include_str!(concat!(
            "../../../sql/postgres/conversation/",
            $name,
            ".sql"
        ))
    };
}

impl Sql {
    fn new(prefix: &TablePrefix) -> Self {
        let render = |template: &str| -> Arc<str> { Arc::from(prefix.render(template)) };
        Self {
            append: render(statement!("append")),
            append_synced: render(statement!("append_synced")),
            tombstone: render(statement!("tombstone")),
            fill_placeholder: render(statement!("fill_placeholder")),
            status_get: render(statement!("status_get")),
            status_swap: render(statement!("status_swap")),
            messages: render(statement!("messages")),
            messages_before: render(statement!("messages_before")),
            conversations: render(statement!("conversations")),
            conversations_before: render(statement!("conversations_before")),
            mark_read: render(statement!("mark_read")),
            last_inbound_at: render(statement!("last_inbound_at")),
            message: render(statement!("message")),
            record_window_event: render(statement!("record_window_event")),
            window_events: render(statement!("window_events")),
            window_events_before: render(statement!("window_events_before")),
            set_thread_owner: render(statement!("set_thread_owner")),
            thread_owner: render(statement!("thread_owner")),
            put_contact: render(statement!("put_contact")),
            remove_contact: render(statement!("remove_contact")),
            contact: render(statement!("contact")),
            contacts: render(statement!("contacts")),
            contacts_after: render(statement!("contacts_after")),
            link_identity: render(statement!("link_identity")),
            identity_links: render(statement!("identity_links")),
            identities: render(statement!("identities")),
            erase_lock_purge: render(statement!("erase_lock_purge")),
            erase_lock_number: render(statement!("erase_lock_number")),
            unsent: render(statement!("unsent")),
            fill_senders: render(statement!("fill_senders")),
            erase_redacting: render(statement!("erase_redacting")),
            erase_deleting: render(statement!("erase_deleting")),
            purge_before: render(statement!("purge_before")),
            trim_conversations: render(statement!("trim_conversations")),
        }
    }
}

impl PostgresConversationStore {
    /// Store on `pool` with the default `wa_` tables. Run
    /// [`migrate`](super::migrate) first.
    pub fn new(pool: PgPool) -> Self {
        Self::with_prefix(pool, TablePrefix::DEFAULT)
    }

    /// Store on `pool` using `prefix`'s tables. Run
    /// [`migrate_with_prefix`](super::migrate_with_prefix) with the same
    /// prefix first.
    pub fn with_prefix(pool: PgPool, prefix: TablePrefix) -> Self {
        let sql = Arc::new(Sql::new(&prefix));
        Self {
            pool,
            prefix,
            sql,
            retention: Retention::Keep,
            erasure_mode: ErasureMode::Redact,
        }
    }

    /// This store applying `retention` in
    /// [`ConversationStore::apply_retention`] (the default keeps
    /// everything).
    #[must_use]
    pub fn with_retention(mut self, retention: Retention) -> Self {
        self.retention = retention;
        self
    }

    /// This store redacting or deleting an erased person's messages in
    /// other conversations (a group's) as `mode` says, in
    /// [`ConversationStore::erase_all`] (the default redacts:
    /// [`ErasureMode::Redact`]).
    #[must_use]
    pub fn with_erasure_mode(mut self, mode: ErasureMode) -> Self {
        self.erasure_mode = mode;
        self
    }

    /// The table prefix in use.
    pub fn prefix(&self) -> &TablePrefix {
        &self.prefix
    }
}

fn direction_str(d: Direction) -> &'static str {
    match d {
        Direction::Inbound => "inbound",
        Direction::Outbound => "outbound",
    }
}

fn parse_direction(s: &str) -> Result<Direction, StorageError> {
    match s {
        "inbound" => Ok(Direction::Inbound),
        "outbound" => Ok(Direction::Outbound),
        other => Err(StorageError::Backend(anyhow::anyhow!(
            "unknown direction `{other}` in the messages table"
        ))),
    }
}

/// `DeliveryStatus` ↔ its serde name, so the column holds exactly what the
/// type serializes to (and a variant added to `meta-whatsapp-core` needs no change here).
fn status_str(status: DeliveryStatus) -> Result<String, StorageError> {
    match serde_json::to_value(status) {
        Ok(serde_json::Value::String(s)) => Ok(s),
        Ok(other) => Err(StorageError::Backend(anyhow::anyhow!(
            "DeliveryStatus serialized to {other}, expected a string"
        ))),
        Err(source) => Err(StorageError::Corrupt {
            key: "status".to_owned(),
            source,
        }),
    }
}

/// A stored status. The error names no message id (see `set_status`).
fn parse_status(s: String) -> Result<DeliveryStatus, StorageError> {
    serde_json::from_value(serde_json::Value::String(s)).map_err(|source| StorageError::Corrupt {
        key: "message status".to_owned(),
        source,
    })
}

/// `ThreadOwner` ↔ its serde name, as for [`status_str`].
fn owner_str(owner: ThreadOwner) -> Result<String, StorageError> {
    match serde_json::to_value(owner) {
        Ok(serde_json::Value::String(s)) => Ok(s),
        Ok(other) => Err(StorageError::Backend(anyhow::anyhow!(
            "ThreadOwner serialized to {other}, expected a string"
        ))),
        Err(source) => Err(StorageError::Corrupt {
            key: "thread owner".to_owned(),
            source,
        }),
    }
}

/// A stored thread owner. The error names no conversation.
fn parse_owner(s: String) -> Result<ThreadOwner, StorageError> {
    serde_json::from_value(serde_json::Value::String(s)).map_err(|source| StorageError::Corrupt {
        key: "thread owner".to_owned(),
        source,
    })
}

/// Content as the text a `json` column stores. `serde_json` writes U+0000
/// as the escape `\u0000`, which `json` keeps as written (`jsonb` refuses
/// it). `what` names the field in an error, never the message.
fn json_text(value: &serde_json::Value, what: &str) -> Result<String, StorageError> {
    serde_json::to_string(value).map_err(|source| StorageError::Corrupt {
        key: what.to_owned(),
        source,
    })
}

/// A `BYTEA` content column back to its text. Our writes are always UTF-8;
/// bytes that are not (a row edited by hand) are
/// [`StorageError::Corrupt`], never replaced. The error names the column,
/// never the content.
fn utf8(column: &str, bytes: Vec<u8>) -> Result<String, StorageError> {
    String::from_utf8(bytes).map_err(|e| StorageError::Corrupt {
        key: column.to_owned(),
        source: serde::de::Error::custom(format_args!(
            "not UTF-8 (valid up to byte {})",
            e.utf8_error().valid_up_to()
        )),
    })
}

fn message_from_row(row: &PgRow) -> Result<StoredMessage, StorageError> {
    let id: String = row.try_get("id").map_err(backend)?;
    let direction: String = row.try_get("direction").map_err(backend)?;
    let status: String = row.try_get("status").map_err(backend)?;
    let status = parse_status(status)?;
    let phone_number_id: String = row.try_get("phone_number_id").map_err(backend)?;
    let contact: String = row.try_get("contact").map_err(backend)?;
    let kind: Vec<u8> = row.try_get("kind_utf8").map_err(backend)?;
    let text: Option<Vec<u8>> = row.try_get("text_utf8").map_err(backend)?;
    Ok(StoredMessage {
        conversation: ConversationKey::new(PhoneNumberId::new_unchecked(phone_number_id), contact),
        direction: parse_direction(&direction)?,
        kind: utf8("kind_utf8", kind)?,
        text: text.map(|t| utf8("text_utf8", t)).transpose()?,
        payload: row.try_get("payload_json").map_err(backend)?,
        status,
        timestamp: row.try_get("ts").map_err(backend)?,
        status_at: row.try_get("status_at").map_err(backend)?,
        error: row.try_get("error_json").map_err(backend)?,
        id: MessageId::new(id),
    })
}

fn window_event_from_row(row: &PgRow) -> Result<WindowEvent, StorageError> {
    let phone_number_id: String = row.try_get("phone_number_id").map_err(backend)?;
    let contact: String = row.try_get("contact").map_err(backend)?;
    let kind: String = row.try_get("kind").map_err(backend)?;
    Ok(WindowEvent {
        conversation: ConversationKey::new(PhoneNumberId::new_unchecked(phone_number_id), contact),
        kind: WindowEventKind::from_name(&kind),
        id: row.try_get("id").map_err(backend)?,
        at: row.try_get("ts").map_err(backend)?,
    })
}

fn owner_from_row(row: &PgRow) -> Result<ThreadOwnership, StorageError> {
    let owner: String = row.try_get("owner").map_err(backend)?;
    let app_id: Option<String> = row.try_get("app_id").map_err(backend)?;
    Ok(ThreadOwnership {
        owner: parse_owner(owner)?,
        role: row.try_get("role").map_err(backend)?,
        app_id: app_id.map(AppId::new_unchecked),
        since: row.try_get("since").map_err(backend)?,
    })
}

/// An optional content column (`*_utf8`) back to its text.
fn optional_utf8(row: &PgRow, column: &str) -> Result<Option<String>, StorageError> {
    let bytes: Option<Vec<u8>> = row.try_get(column).map_err(backend)?;
    bytes.map(|b| utf8(column, b)).transpose()
}

fn contact_from_row(row: &PgRow) -> Result<StoredContact, StorageError> {
    let phone_number_id: String = row.try_get("phone_number_id").map_err(backend)?;
    let contact: String = row.try_get("contact").map_err(backend)?;
    let user_id: Option<String> = row.try_get("user_id").map_err(backend)?;
    let parent_user_id: Option<String> = row.try_get("parent_user_id").map_err(backend)?;
    Ok(StoredContact {
        key: ConversationKey::new(PhoneNumberId::new_unchecked(phone_number_id), contact),
        full_name: optional_utf8(row, "full_name_utf8")?,
        first_name: optional_utf8(row, "first_name_utf8")?,
        phone_number: row.try_get("phone_number").map_err(backend)?,
        user_id: user_id.map(UserId::new),
        parent_user_id: parent_user_id.map(UserId::new),
        username: optional_utf8(row, "username_utf8")?,
        synced_at: row.try_get("synced_at").map_err(backend)?,
    })
}

fn link_from_row(row: &PgRow) -> Result<IdentityLink, StorageError> {
    let phone_number_id: String = row.try_get("phone_number_id").map_err(backend)?;
    Ok(IdentityLink {
        phone_number_id: PhoneNumberId::new_unchecked(phone_number_id),
        previous: row.try_get("previous").map_err(backend)?,
        current: row.try_get("current").map_err(backend)?,
        at: row.try_get("ts").map_err(backend)?,
    })
}

/// [`StoredMessage::sender`] of an inbound message whose payload is
/// `payload`, for a row read without its other columns.
fn inbound_sender(payload: serde_json::Value) -> Option<String> {
    let message = StoredMessage {
        id: MessageId::new(String::new()),
        conversation: ConversationKey::new(
            PhoneNumberId::new_unchecked(String::new()),
            String::new(),
        ),
        direction: Direction::Inbound,
        kind: String::new(),
        text: None,
        payload,
        status: DeliveryStatus::Received,
        timestamp: OffsetDateTime::UNIX_EPOCH,
        status_at: None,
        error: None,
    };
    message.sender().map(str::to_owned)
}

/// A `count(*)` column as a `u64`: never negative.
fn count(row: &PgRow, index: usize) -> Result<u64, StorageError> {
    let n: i64 = row.try_get(index).map_err(backend)?;
    Ok(u64::try_from(n).unwrap_or(0))
}

fn summary_from_row(row: &PgRow) -> Result<ConversationSummary, StorageError> {
    let phone_number_id: String = row.try_get("phone_number_id").map_err(backend)?;
    let contact: String = row.try_get("contact").map_err(backend)?;
    let unread: i64 = row.try_get("unread").map_err(backend)?;
    let last_text: Option<Vec<u8>> = row.try_get("last_text_utf8").map_err(backend)?;
    Ok(ConversationSummary {
        key: ConversationKey::new(PhoneNumberId::new_unchecked(phone_number_id), contact),
        last_message_at: row.try_get("last_message_at").map_err(backend)?,
        last_inbound_at: row.try_get("last_inbound_at").map_err(backend)?,
        last_text: last_text.map(|t| utf8("last_text_utf8", t)).transpose()?,
        // Never negative: it only grows by 1 and resets to 0.
        unread: u64::try_from(unread).unwrap_or(0),
    })
}

impl PostgresConversationStore {
    /// Run an append statement (`sql`) for `message`.
    async fn insert(&self, sql: &Arc<str>, message: &StoredMessage) -> Result<bool, StorageError> {
        let status = status_str(message.status)?;
        let payload = json_text(&message.payload, "message payload")?;
        let error = message
            .error
            .as_ref()
            .map(|e| json_text(e, "message error"))
            .transpose()?;
        let row = sqlx::query(AssertSqlSafe(Arc::clone(sql)))
            .bind(message.id.as_str())
            .bind(message.conversation.phone_number_id.as_str())
            .bind(message.conversation.contact.as_str())
            .bind(direction_str(message.direction))
            .bind(message.kind.as_bytes())
            .bind(message.text.as_deref().map(str::as_bytes))
            .bind(payload)
            .bind(status)
            .bind(message.timestamp)
            .bind(message.status_at)
            .bind(error)
            .bind(message.sender())
            .fetch_optional(&self.pool)
            .await
            .map_err(backend)?;
        Ok(row.is_some())
    }

    /// Move message `id` of `phone_number_id` (in `direction` only, when
    /// given) to `status` if that supersedes the stored one: see the module
    /// docs.
    async fn set_status(
        &self,
        phone_number_id: &PhoneNumberId,
        id: &MessageId,
        direction: Option<Direction>,
        status: DeliveryStatus,
        at: OffsetDateTime,
        error: Option<&serde_json::Value>,
    ) -> Result<bool, StorageError> {
        let new = status_str(status)?;
        let error = error.map(|e| json_text(e, "message error")).transpose()?;
        let direction = direction.map(direction_str);
        for _ in 0..MAX_STATUS_ROUNDS {
            let current: Option<String> =
                sqlx::query_scalar(AssertSqlSafe(Arc::clone(&self.sql.status_get)))
                    .bind(id.as_str())
                    .bind(phone_number_id.as_str())
                    .bind(direction)
                    .fetch_optional(&self.pool)
                    .await
                    .map_err(backend)?;
            let Some(current) = current else {
                // A status for a message sent elsewhere, for another
                // business number's message, or a revoke of the other
                // direction.
                return Ok(false);
            };
            if !status.supersedes(parse_status(current.clone())?) {
                return Ok(false);
            }
            let done = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.status_swap)))
                .bind(id.as_str())
                .bind(phone_number_id.as_str())
                .bind(&current)
                .bind(&new)
                .bind(at)
                .bind(error.as_deref())
                .bind(direction)
                .execute(&self.pool)
                .await
                .map_err(backend)?;
            if done.rows_affected() == 1 {
                return Ok(true);
            }
            // Someone else moved the status between our read and our swap;
            // decide again against what they wrote.
        }
        // No message id: it is a Meta id derived from the customer's phone
        // number, and this error is logged.
        Err(StorageError::Backend(anyhow::anyhow!(
            "a message status kept changing; gave up after {MAX_STATUS_ROUNDS} rounds"
        )))
    }
}

#[async_trait]
impl ConversationStore for PostgresConversationStore {
    async fn append(&self, message: StoredMessage) -> Result<bool, StorageError> {
        self.insert(&self.sql.append, &message).await
    }

    async fn append_synced(&self, messages: Vec<StoredMessage>) -> Result<Vec<bool>, StorageError> {
        if messages.is_empty() {
            return Ok(Vec::new());
        }
        let n = messages.len();
        let mut ids = Vec::with_capacity(n);
        let mut numbers = Vec::with_capacity(n);
        let mut contacts = Vec::with_capacity(n);
        let mut directions = Vec::with_capacity(n);
        let mut kinds = Vec::with_capacity(n);
        let mut texts = Vec::with_capacity(n);
        let mut payloads = Vec::with_capacity(n);
        let mut statuses = Vec::with_capacity(n);
        let mut timestamps = Vec::with_capacity(n);
        let mut status_ats = Vec::with_capacity(n);
        let mut errors = Vec::with_capacity(n);
        let mut senders = Vec::with_capacity(n);
        for m in &messages {
            ids.push(m.id.as_str());
            numbers.push(m.conversation.phone_number_id.as_str());
            contacts.push(m.conversation.contact.as_str());
            directions.push(direction_str(m.direction));
            kinds.push(m.kind.as_bytes());
            texts.push(m.text.as_deref().map(str::as_bytes));
            payloads.push(json_text(&m.payload, "message payload")?);
            statuses.push(status_str(m.status)?);
            timestamps.push(m.timestamp);
            status_ats.push(m.status_at);
            errors.push(
                m.error
                    .as_ref()
                    .map(|e| json_text(e, "message error"))
                    .transpose()?,
            );
            senders.push(m.sender());
        }
        let inserted: Vec<String> =
            sqlx::query_scalar(AssertSqlSafe(Arc::clone(&self.sql.append_synced)))
                .bind(&ids)
                .bind(&numbers)
                .bind(&contacts)
                .bind(&directions)
                .bind(&kinds)
                .bind(&texts)
                .bind(&payloads)
                .bind(&statuses)
                .bind(&timestamps)
                .bind(&status_ats)
                .bind(&errors)
                .bind(&senders)
                .fetch_all(&self.pool)
                .await
                .map_err(backend)?;
        // The first occurrence of each inserted id is the one inserted.
        let mut inserted: std::collections::HashSet<String> = inserted.into_iter().collect();
        Ok(messages
            .iter()
            .map(|m| inserted.remove(m.id.as_str()))
            .collect())
    }

    async fn revoke(
        &self,
        key: &ConversationKey,
        id: &MessageId,
        direction: Direction,
        at: OffsetDateTime,
    ) -> Result<bool, StorageError> {
        let tombstone = StoredMessage::tombstone(key, id, direction, at);
        if self.insert(&self.sql.tombstone, &tombstone).await? {
            return Ok(true);
        }
        self.set_status(
            &key.phone_number_id,
            id,
            Some(direction),
            DeliveryStatus::Deleted,
            at,
            None,
        )
        .await
    }

    async fn fill_media_placeholder(
        &self,
        phone_number_id: &PhoneNumberId,
        id: &MessageId,
        kind: String,
        text: Option<String>,
        payload: serde_json::Value,
    ) -> Result<bool, StorageError> {
        let filled: i64 = sqlx::query_scalar(AssertSqlSafe(Arc::clone(&self.sql.fill_placeholder)))
            .bind(id.as_str())
            .bind(phone_number_id.as_str())
            .bind(kind.into_bytes())
            .bind(text.map(String::into_bytes))
            .bind(json_text(&payload, "message payload")?)
            .bind(StoredMessage::MEDIA_PLACEHOLDER.as_bytes())
            .bind(status_str(DeliveryStatus::Deleted)?)
            .fetch_one(&self.pool)
            .await
            .map_err(backend)?;
        Ok(filled > 0)
    }

    async fn update_status(
        &self,
        phone_number_id: &PhoneNumberId,
        id: &MessageId,
        status: DeliveryStatus,
        at: OffsetDateTime,
        error: Option<serde_json::Value>,
    ) -> Result<bool, StorageError> {
        self.set_status(phone_number_id, id, None, status, at, error.as_ref())
            .await
    }

    async fn messages(
        &self,
        key: &ConversationKey,
        before: Option<(OffsetDateTime, MessageId)>,
        limit: usize,
    ) -> Result<Vec<StoredMessage>, StorageError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let query = match &before {
            None => sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.messages))),
            Some(_) => sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.messages_before))),
        }
        .bind(key.phone_number_id.as_str())
        .bind(key.contact.as_str())
        .bind(to_i64(limit));
        let query = match &before {
            None => query,
            Some((at, id)) => query.bind(*at).bind(id.as_str()),
        };
        let rows = query.fetch_all(&self.pool).await.map_err(backend)?;
        rows.iter().map(message_from_row).collect()
    }

    async fn conversations(
        &self,
        phone_number_id: &PhoneNumberId,
        before: Option<(OffsetDateTime, String)>,
        limit: usize,
    ) -> Result<Vec<ConversationSummary>, StorageError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let query = match &before {
            None => sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.conversations))),
            Some(_) => sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.conversations_before))),
        }
        .bind(phone_number_id.as_str())
        .bind(to_i64(limit));
        let query = match &before {
            None => query,
            Some((at, contact)) => query.bind(*at).bind(contact.as_str()),
        };
        let rows = query.fetch_all(&self.pool).await.map_err(backend)?;
        rows.iter().map(summary_from_row).collect()
    }

    async fn mark_read(&self, key: &ConversationKey) -> Result<(), StorageError> {
        sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.mark_read)))
            .bind(key.phone_number_id.as_str())
            .bind(key.contact.as_str())
            .execute(&self.pool)
            .await
            .map_err(backend)?;
        Ok(())
    }

    async fn last_inbound_at(
        &self,
        key: &ConversationKey,
    ) -> Result<Option<OffsetDateTime>, StorageError> {
        let at: Option<Option<OffsetDateTime>> =
            sqlx::query_scalar(AssertSqlSafe(Arc::clone(&self.sql.last_inbound_at)))
                .bind(key.phone_number_id.as_str())
                .bind(key.contact.as_str())
                .fetch_optional(&self.pool)
                .await
                .map_err(backend)?;
        Ok(at.flatten())
    }

    async fn message(
        &self,
        phone_number_id: &PhoneNumberId,
        id: &MessageId,
    ) -> Result<Option<StoredMessage>, StorageError> {
        let row = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.message)))
            .bind(id.as_str())
            .bind(phone_number_id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(backend)?;
        row.as_ref().map(message_from_row).transpose()
    }

    async fn record_window_event(&self, event: WindowEvent) -> Result<bool, StorageError> {
        let row = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.record_window_event)))
            .bind(event.conversation.phone_number_id.as_str())
            .bind(event.id.as_str())
            .bind(event.conversation.contact.as_str())
            .bind(event.kind.as_str())
            .bind(event.at)
            .fetch_optional(&self.pool)
            .await
            .map_err(backend)?;
        Ok(row.is_some())
    }

    async fn window_events(
        &self,
        key: &ConversationKey,
        before: Option<(OffsetDateTime, String)>,
        limit: usize,
    ) -> Result<Vec<WindowEvent>, StorageError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let query = match &before {
            None => sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.window_events))),
            Some(_) => sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.window_events_before))),
        }
        .bind(key.phone_number_id.as_str())
        .bind(key.contact.as_str())
        .bind(to_i64(limit));
        let query = match &before {
            None => query,
            Some((at, id)) => query.bind(*at).bind(id.as_str()),
        };
        let rows = query.fetch_all(&self.pool).await.map_err(backend)?;
        rows.iter().map(window_event_from_row).collect()
    }

    async fn set_thread_owner(
        &self,
        key: &ConversationKey,
        ownership: ThreadOwnership,
    ) -> Result<bool, StorageError> {
        let row = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.set_thread_owner)))
            .bind(key.phone_number_id.as_str())
            .bind(key.contact.as_str())
            .bind(owner_str(ownership.owner)?)
            .bind(ownership.role.as_deref())
            .bind(ownership.app_id.as_ref().map(AppId::as_str))
            .bind(ownership.since)
            .fetch_optional(&self.pool)
            .await
            .map_err(backend)?;
        Ok(row.is_some())
    }

    async fn thread_owner(
        &self,
        key: &ConversationKey,
    ) -> Result<Option<ThreadOwnership>, StorageError> {
        let row = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.thread_owner)))
            .bind(key.phone_number_id.as_str())
            .bind(key.contact.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(backend)?;
        row.as_ref().map(owner_from_row).transpose()
    }

    async fn put_contact(&self, contact: StoredContact) -> Result<bool, StorageError> {
        let row = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.put_contact)))
            .bind(contact.key.phone_number_id.as_str())
            .bind(contact.key.contact.as_str())
            .bind(contact.full_name.as_deref().map(str::as_bytes))
            .bind(contact.first_name.as_deref().map(str::as_bytes))
            .bind(contact.phone_number.as_deref())
            .bind(contact.user_id.as_ref().map(UserId::as_str))
            .bind(contact.parent_user_id.as_ref().map(UserId::as_str))
            .bind(contact.username.as_deref().map(str::as_bytes))
            .bind(contact.synced_at)
            .fetch_optional(&self.pool)
            .await
            .map_err(backend)?;
        Ok(row.is_some())
    }

    async fn remove_contact(
        &self,
        key: &ConversationKey,
        at: OffsetDateTime,
    ) -> Result<bool, StorageError> {
        sqlx::query_scalar(AssertSqlSafe(Arc::clone(&self.sql.remove_contact)))
            .bind(key.phone_number_id.as_str())
            .bind(key.contact.as_str())
            .bind(at)
            .fetch_one(&self.pool)
            .await
            .map_err(backend)
    }

    async fn contact(&self, key: &ConversationKey) -> Result<Option<StoredContact>, StorageError> {
        let row = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.contact)))
            .bind(key.phone_number_id.as_str())
            .bind(key.contact.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(backend)?;
        row.as_ref().map(contact_from_row).transpose()
    }

    async fn contacts(
        &self,
        phone_number_id: &PhoneNumberId,
        after: Option<String>,
        limit: usize,
    ) -> Result<Vec<StoredContact>, StorageError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let query = match &after {
            None => sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.contacts))),
            Some(_) => sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.contacts_after))),
        }
        .bind(phone_number_id.as_str())
        .bind(to_i64(limit));
        let query = match &after {
            None => query,
            Some(contact) => query.bind(contact.as_str()),
        };
        let rows = query.fetch_all(&self.pool).await.map_err(backend)?;
        rows.iter().map(contact_from_row).collect()
    }

    async fn link_identity(&self, link: IdentityLink) -> Result<bool, StorageError> {
        let row = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.link_identity)))
            .bind(link.phone_number_id.as_str())
            .bind(link.previous.as_str())
            .bind(link.current.as_str())
            .bind(link.at)
            .fetch_optional(&self.pool)
            .await
            .map_err(backend)?;
        Ok(row.is_some())
    }

    async fn identity_links(
        &self,
        key: &ConversationKey,
    ) -> Result<Vec<IdentityLink>, StorageError> {
        let rows = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.identity_links)))
            .bind(key.phone_number_id.as_str())
            .bind(key.contact.as_str())
            .fetch_all(&self.pool)
            .await
            .map_err(backend)?;
        rows.iter().map(link_from_row).collect()
    }

    async fn identities(&self, key: &ConversationKey) -> Result<BTreeSet<String>, StorageError> {
        let ids: Vec<String> = sqlx::query_scalar(AssertSqlSafe(Arc::clone(&self.sql.identities)))
            .bind(key.phone_number_id.as_str())
            .bind(key.contact.as_str())
            .fetch_all(&self.pool)
            .await
            .map_err(backend)?;
        Ok(ids.into_iter().collect())
    }

    async fn erase_all(
        &self,
        phone_number_id: &PhoneNumberId,
        contacts: &[String],
    ) -> Result<Erased, StorageError> {
        if contacts.is_empty() {
            return Ok(Erased::default());
        }
        let (sql, kind) = if self.erasure_mode == ErasureMode::Delete {
            (&self.sql.erase_deleting, StoredMessage::REVOKED)
        } else {
            // `Redact`, and any mode added later: never keep the content.
            (&self.sql.erase_redacting, StoredMessage::ERASED)
        };
        let mut tx = self.pool.begin().await.map_err(backend)?;
        // The purge lock shared, then the number lock exclusive: see the
        // module docs. Each its own statement, so the deletion's snapshot
        // is taken after both are held.
        sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.erase_lock_purge)))
            .execute(&mut *tx)
            .await
            .map_err(backend)?;
        sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.erase_lock_number)))
            .bind(phone_number_id.as_str())
            .execute(&mut *tx)
            .await
            .map_err(backend)?;
        // Rows without a sender get it from their payload first, so that
        // the deletion matches them too.
        let unsent: Vec<(String, serde_json::Value)> =
            sqlx::query_as(AssertSqlSafe(Arc::clone(&self.sql.unsent)))
                .bind(phone_number_id.as_str())
                .fetch_all(&mut *tx)
                .await
                .map_err(backend)?;
        let (ids, senders): (Vec<String>, Vec<String>) = unsent
            .into_iter()
            .filter_map(|(id, payload)| inbound_sender(payload).map(|sender| (id, sender)))
            .unzip();
        if !ids.is_empty() {
            sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.fill_senders)))
                .bind(phone_number_id.as_str())
                .bind(&ids)
                .bind(&senders)
                .execute(&mut *tx)
                .await
                .map_err(backend)?;
        }
        // An empty id names no one: it matches what is keyed by it, never a
        // contact's other ids nor a link's sides.
        let named: Vec<&str> = contacts
            .iter()
            .map(String::as_str)
            .filter(|id| !id.is_empty())
            .collect();
        let row = sqlx::query(AssertSqlSafe(Arc::clone(sql)))
            .bind(phone_number_id.as_str())
            .bind(contacts)
            .bind(kind.as_bytes())
            .bind(&named)
            .fetch_one(&mut *tx)
            .await
            .map_err(backend)?;
        tx.commit().await.map_err(backend)?;
        Ok(Erased {
            messages: count(&row, 0)?,
            conversations: count(&row, 1)?,
            window_events: count(&row, 2)?,
            thread_owners: count(&row, 3)?,
            contacts: count(&row, 4)?,
            identity_links: count(&row, 5)?,
            group_messages: count(&row, 6)?,
        })
    }

    fn erasure_mode(&self) -> ErasureMode {
        self.erasure_mode
    }

    async fn purge_before(
        &self,
        phone_number_id: Option<&PhoneNumberId>,
        cutoff: OffsetDateTime,
    ) -> Result<Purged, StorageError> {
        // One call: the function takes the purge lock, exclusive, then
        // purges (migration 5).
        let row = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.purge_before)))
            .bind(cutoff)
            .bind(phone_number_id.map(PhoneNumberId::as_str))
            .fetch_one(&self.pool)
            .await
            .map_err(backend)?;
        Ok(Purged {
            messages: count(&row, 0)?,
            conversations: count(&row, 1)?,
            window_events: count(&row, 2)?,
            thread_owners: count(&row, 3)?,
            contact_removals: count(&row, 4)?,
        })
    }

    fn retention(&self) -> Retention {
        self.retention
    }

    async fn trim_conversations(
        &self,
        phone_number_id: Option<&PhoneNumberId>,
        keep_last: usize,
    ) -> Result<Purged, StorageError> {
        // One call: the function takes the purge lock, exclusive (a trim
        // takes its rows' locks in the order of its plan, like a purge, so
        // trims, purges and erasures take turns: see the module docs), then
        // trims (migration 5).
        let row = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.trim_conversations)))
            .bind(to_i64(keep_last))
            .bind(phone_number_id.map(PhoneNumberId::as_str))
            .fetch_one(&self.pool)
            .await
            .map_err(backend)?;
        Ok(Purged {
            messages: count(&row, 0)?,
            conversations: count(&row, 1)?,
            ..Purged::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_names_round_trip_through_serde() {
        use DeliveryStatus as S;
        for s in [
            S::Received,
            S::Accepted,
            S::Sent,
            S::Delivered,
            S::Read,
            S::Played,
            S::Failed,
            S::Deleted,
        ] {
            let name = status_str(s).unwrap();
            assert_eq!(parse_status(name).unwrap(), s);
        }
        assert_eq!(status_str(S::Delivered).unwrap(), "delivered");
        assert!(matches!(
            parse_status("warning".to_owned()),
            Err(StorageError::Corrupt { .. })
        ));
    }

    #[test]
    fn owner_names_round_trip_through_serde() {
        for owner in [
            ThreadOwner::ThisApp,
            ThreadOwner::AnotherApp,
            ThreadOwner::Idle,
        ] {
            assert_eq!(parse_owner(owner_str(owner).unwrap()).unwrap(), owner);
        }
        assert!(matches!(
            parse_owner("somebody".to_owned()),
            Err(StorageError::Corrupt { .. })
        ));
    }

    /// `sql` without its `--` comments, its whitespace runs one space.
    fn words(sql: &str) -> String {
        sql.lines()
            .map(|line| line.find("--").map_or(line, |i| &line[..i]))
            .collect::<Vec<_>>()
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Migration 5 under the default prefix: the purge and trim functions.
    fn migration_5() -> String {
        words(&TablePrefix::DEFAULT.render(include_str!(
            "../../../migrations/0005_conversation_functions.sql"
        )))
    }

    /// The body of function `name` of migration 5, from its `BEGIN`.
    fn function_body(name: &str) -> String {
        let migration = migration_5();
        let start = migration
            .find(&format!("CREATE FUNCTION {name}("))
            .unwrap_or_else(|| panic!("{name} in migration 5"));
        let body = &migration[start..];
        let body = &body[body.find("$$").unwrap() + 2..];
        body[..body.find("$$").unwrap()].trim().to_owned()
    }

    /// The advisory locks are stable identifiers: replicas of two
    /// revisions must take the same ones (`docs/architecture.md`). `\x77`
    /// is `w`, so a search-and-replace of the prefix cannot rewrite this
    /// pin along with the code.
    #[test]
    fn the_locks_are_pinned() {
        let sql = Sql::new(&TablePrefix::DEFAULT);
        let number = "'\x77a_messages'::regclass::oid::int4, hashtext(";
        let purge = "'\x77a_conversations'::regclass::oid::int4, 0";
        assert_eq!(
            words(&sql.erase_lock_purge),
            format!("SELECT pg_advisory_xact_lock_shared({purge})")
        );
        assert_eq!(
            words(&sql.erase_lock_number),
            format!("SELECT pg_advisory_xact_lock({number}$1))")
        );
        assert!(
            words(&sql.append).starts_with(&format!(
                "WITH lock AS MATERIALIZED (SELECT pg_advisory_xact_lock_shared({number}$2))), "
            )),
            "{}",
            sql.append
        );
        assert!(
            words(&sql.append_synced).contains(&format!(
                "SELECT pg_advisory_xact_lock_shared({number}number)) \
                 FROM unnest($2::text[]) AS number GROUP BY number ORDER BY number"
            )),
            "{}",
            sql.append_synced
        );
        // The purge and the trim take the purge lock, exclusive, first
        // thing in their function, which the store calls.
        for (function, call) in [
            ("\x77a_conversation_purge_v1", &sql.purge_before),
            ("\x77a_conversation_trim_v1", &sql.trim_conversations),
        ] {
            assert!(
                function_body(function).starts_with(&format!(
                    "BEGIN PERFORM pg_advisory_xact_lock({purge}); IF number_id IS NULL THEN "
                )),
                "{function}"
            );
            assert!(
                words(call).contains(&format!("FROM {function}($1, $2)")),
                "{call}"
            );
        }
    }

    /// A trim of one number ranks and deletes that number's rows only, so
    /// the deletion reads its range of the conversation index, not every
    /// row of the table (the plan a join on `id` alone gets: measured,
    /// a sequential scan of every number's rows); a trim of every number
    /// is restricted by nothing. So is a purge.
    #[test]
    fn a_trim_of_one_number_reads_its_rows_only() {
        let trim = function_body("\x77a_conversation_trim_v1");
        let (every, one) = trim.split_once(" ELSE ").unwrap();
        assert!(
            one.contains("FROM \x77a_messages WHERE phone_number_id = number_id ")
                && one.contains(
                    "WHERE t.id = r.id AND r.n > keep_last AND t.phone_number_id = number_id "
                ),
            "{one}"
        );
        let every = every.split_once(" THEN ").unwrap().1;
        assert!(!every.contains("= number_id"), "{every}");
        let purge = function_body("\x77a_conversation_purge_v1");
        let (every, one) = purge.split_once(" ELSE ").unwrap();
        let every = every.split_once(" THEN ").unwrap().1;
        assert!(!every.contains("= number_id"), "{every}");
        assert_eq!(
            one.matches("AND phone_number_id = number_id").count(),
            5,
            "{one}"
        );
    }

    /// The rows an erasure fills the sender of are migration 4's
    /// `messages_unsent_idx`, word for word (or the planner would not use
    /// the index), and skip this crate's own kinds, whose payload is `{}`.
    #[test]
    fn the_unsent_rows_are_the_indexed_ones() {
        let migration = words(include_str!(
            "../../../migrations/0004_conversation_records.sql"
        ));
        let index = "ON {prefix}messages (phone_number_id) WHERE ";
        let start = migration.find(index).unwrap() + index.len();
        let unsent = &migration[start..];
        let unsent = &unsent[..unsent.find(';').unwrap()];
        for kind in [StoredMessage::REVOKED, StoredMessage::ERASED] {
            assert!(unsent.contains(&format!("kind_utf8 <> '{kind}'::bytea")));
        }
        let sql = Sql::new(&TablePrefix::DEFAULT);
        assert!(
            words(&sql.unsent).ends_with(&format!("WHERE phone_number_id = $1 AND {unsent}")),
            "{unsent}"
        );
        assert!(
            words(&sql.fill_senders).ends_with(&format!("AND m.id = t.row_id AND {unsent}")),
            "{unsent}"
        );
        let payload = serde_json::json!({"from": "16505551234", "from_user_id": "US.\u{0}"});
        assert_eq!(
            inbound_sender(payload).as_deref(),
            Some("16505551234"),
            "the rule of `StoredMessage::sender`"
        );
    }

    #[test]
    fn directions_round_trip() {
        for d in [Direction::Inbound, Direction::Outbound] {
            assert_eq!(parse_direction(direction_str(d)).unwrap(), d);
        }
        assert!(parse_direction("sideways").is_err());
    }
}
