//! Postgres adapters (feature `postgres`): [`PostgresKvStore`] and
//! [`PostgresConversationStore`] over a [`sqlx::PgPool`].
//!
//! ```no_run
//! # async fn demo() -> Result<(), Box<dyn std::error::Error>> {
//! use meta_whatsapp_adapters::store::postgres::{self, PostgresConversationStore, PostgresKvStore};
//!
//! let pool = sqlx::PgPool::connect(&std::env::var("DATABASE_URL")?).await?;
//! postgres::migrate(&pool).await?; // idempotent; run it at startup
//! let kv = PostgresKvStore::new(pool.clone());
//! let inbox = PostgresConversationStore::new(pool);
//! # Ok(()) }
//! ```
//!
//! # Schema and migrations
//!
//! [`migrate`] runs the migrations embedded from `crates/meta-whatsapp-adapters/migrations`
//! (with `sqlx::migrate!`, so the SQL ships inside the binary). Every table,
//! index and sequence name starts with a [`TablePrefix`] (`wa_` by default),
//! and so does the migration bookkeeping table (`wa_sqlx_migrations`): this
//! crate's migration history never mixes with your application's own
//! `_sqlx_migrations`, and two prefixes can live side by side in one schema.
//! Tables land in the first schema of the connection's `search_path`.
//!
//! All queries are runtime queries (no `query!` macros): building never needs
//! a database. Each statement is a file under
//! `crates/meta-whatsapp-adapters/sql/postgres/<area>/<operation>.sql` (`kv`
//! for [`PostgresKvStore`], `conversation` for
//! [`PostgresConversationStore`]), embedded at compile time and rendered for
//! the store's [`TablePrefix`] once, when the store is built: the same
//! placeholder the migrations use, so the SQL you read there is the SQL that
//! runs.
//!
//! # Functions (migration `0005`)
//!
//! Migration 5 creates two PL/pgSQL functions, so that
//! [`ConversationStore::purge_before`] and
//! [`ConversationStore::trim_conversations`] are one round trip each
//! instead of a client-side transaction of four (`BEGIN`, the purge lock,
//! the statement, `COMMIT`): `<prefix>conversation_purge_v1(cutoff
//! timestamptz, number_id text)` and `<prefix>conversation_trim_v1(keep_last
//! bigint, number_id text)` (`number_id` NULL: every business number). Each
//! takes the same advisory lock, then runs the same statement, with a
//! snapshot taken after the lock as before. They run with the caller's
//! rights and resolve tables in the caller's `search_path`, like the
//! statements. Their names carry a version and are stable identifiers: a
//! later change is a `_v2` beside them, created by a later migration, so
//! that replicas of two releases each call their own. Migration 5 changes
//! no table: an instance of the previous revision keeps working beside it
//! (it runs the same statements in its own transaction, under the same
//! lock), but its `migrate` then refuses the database (`VersionMissing(5)`).
//!
//! [`ConversationStore::purge_before`]: meta_whatsapp_core::store::ConversationStore::purge_before
//! [`ConversationStore::trim_conversations`]: meta_whatsapp_core::store::ConversationStore::trim_conversations
//!
//! # The database server's clock is the clock
//!
//! Expiry is evaluated with Postgres `now()`, never with the application's
//! clock: `Expiry::After(d)` means `d` after the server's `now()`, and a
//! record is invisible once the server's `now()` reaches `expires_at`.
//! This keeps every application instance consistent with the others, but
//! `Expiry::At(t)` is compared against the server's time — keep the
//! database host on NTP. `now()` is the start of the (single-statement)
//! transaction, and Postgres keeps microseconds, so `expires_at` and message
//! timestamps come back truncated to microseconds. An `Expiry::After` that
//! would land after year 9999 by that clock is stored as "never", as
//! `MemoryKvStore` does (`OffsetDateTime` could not read such a deadline
//! back).
//!
//! # Content keeps U+0000
//!
//! Postgres `text` cannot hold the NUL character and `jsonb` refuses a
//! `\u0000` escape, so [`PostgresConversationStore`] keeps message content
//! in types that can (migration `0003`):
//!
//! | Content | Column | Type |
//! | --- | --- | --- |
//! | `kind`, `text` | `kind_utf8`, `text_utf8` | `BYTEA`, the UTF-8 bytes |
//! | `payload`, `error` | `payload_json`, `error_json` | `JSON`, the document's text as written |
//! | the summary's `last_text` | `last_text_utf8` | `BYTEA`, the UTF-8 bytes |
//! | a synced contact's `full_name`, `first_name`, `username` (migration `0004`) | `full_name_utf8`, `first_name_utf8`, `username_utf8` | `BYTEA`, the UTF-8 bytes |
//!
//! Every string round-trips exactly, U+0000 included, in JSON strings and
//! object keys alike, and a NUL never reads back as U+FFFD (nor two keys
//! differing only by one as a single key). A `*_utf8` value that is not
//! UTF-8 (only a hand edit can make one) reads as `StorageError::Corrupt`
//! naming the column, never as a replacement character. What it costs, if
//! you query these tables yourself:
//!
//! - **Search and preview are bytes.** Decode `text_utf8` and
//!   `last_text_utf8` in your application (they are UTF-8).
//!   `convert_from(text_utf8, 'UTF8')` fails on a row holding a NUL, and
//!   that one row fails the whole statement; search in SQL on the bytes
//!   instead, e.g. `position(convert_to($1, 'UTF8') IN text_utf8) > 0`
//!   (exact and case-sensitive), or keep your own search index.
//! - **Payload fields are neither indexable nor safe to extract.** `json`
//!   has no equality operator and no b-tree or GIN operator class: `=`,
//!   `DISTINCT`, `GROUP BY` and `UNION` on `payload_json` or `error_json`
//!   fail on every row, and the `jsonb` operators and functions (`@>`,
//!   `?`, `jsonb_*`, `jsonb_path_*`) need a cast to `jsonb`. That cast,
//!   `->`, `->>`, `#>>` and the `json_*` functions that read keys or
//!   fields fail on a document holding `\u0000` *anywhere*, even under
//!   another key, and that one row fails the whole statement. Never put an
//!   expression index, a check constraint or a generated column on
//!   `payload_json` or `error_json`: the insert of such a message would
//!   fail, and the webhook batch with it. Read the payload in your
//!   application instead.
//! - **Names and types changed.** SQL that names `kind`, `text`,
//!   `payload`, `error` or `last_text` fails ("column does not exist"), and
//!   change-data-capture or ETL consumers of these tables see the new
//!   names, `bytea` and `json`.
//! - **Size**: `json` keeps the text (no binary form), usually a little
//!   smaller than `jsonb` for message payloads; each `->` re-parses it.
//!
//! Ordering never involves content: history pages by `(ts, id)`, the inbox by
//! `(last_message_at, contact)`, all `COLLATE "C"` or timestamps.
//!
//! **Identifiers keep `TEXT` and refuse U+0000**: a message id, contact (a
//! BSUID, `wa_id` or group id) or phone number id holding one, and a
//! [`StoreKey`](meta_whatsapp_core::store::StoreKey) namespace or key holding one, are
//! rejected with `StorageError::Backend`. Meta assigns those ids and never
//! with a NUL; `meta_whatsapp_rs::inbox::InboxSink` skips a history item that has one.
//! (The memory and Redis stores accept NUL there.) `PostgresKvStore` values
//! are `BYTEA`: any bytes, NUL included.
//!
//! # The records beside the history (migration `0004`)
//!
//! Migration 4 adds `wa_window_events`, `wa_thread_owners`,
//! `wa_synced_contacts` and `wa_identity_links` (window events, thread
//! ownership, the coexistence address book and the links between a
//! person's identities: see [`PostgresConversationStore`]), a nullable
//! `sender` column on `wa_messages` with its index,
//! `wa_messages_sender_idx` (who sent an inbound message, which an
//! erasure matches a person's group messages on), and two indexes for
//! purge by age, `wa_messages_ts_idx` and `wa_conversations_last_idx`. It
//! changes no existing column, so an instance of the previous revision
//! keeps working beside it (it only lacks the new methods, and writes no
//! sender), but its `migrate` then refuses the database
//! (`VersionMissing(4)`): upgrade every instance before running one that
//! migrates at startup again, or migrate from the new revision only.
//!
//! It back-fills the sender of every inbound message already stored, by
//! [`StoredMessage::sender`]'s rule, except where the payload's text holds
//! the escape `\u0000` (the `json` operators fail on a NUL; a text
//! holding a backslash then `u0000` is skipped too). Those rows, and the
//! group messages an instance of the previous revision records after the
//! migration (it writes no sender), get their sender from the first
//! erasure on their number, which reads their payloads in Rust
//! (`wa_messages_unsent_idx` finds them): an erasure reaches them all.
//! Its indexes hold back writes to the messages and conversations tables
//! while they are built, and adding the `sender` column locks
//! `wa_messages` against reads too (`ACCESS EXCLUSIVE`) until the
//! migration commits, after its `UPDATE` wrote every inbound row. On a
//! large inbox, run [`migrate`] from a one-off job, as for migration 3
//! below, with a `lock_timeout`.
//!
//! Every table the adapter keeps about a contact is keyed by business
//! number and contact (a link by business number and its two
//! identities): [`ConversationStore::erase_all`] deletes from
//! `wa_messages`, `wa_conversations`, `wa_window_events`,
//! `wa_thread_owners`, `wa_synced_contacts` and `wa_identity_links`, and
//! redacts or deletes the person's group messages, in one statement.
//!
//! [`ConversationStore::erase_all`]: meta_whatsapp_core::store::ConversationStore::erase_all
//! [`StoredMessage::sender`]: meta_whatsapp_core::store::StoredMessage::sender
//!
//! # Upgrading to lossless content (migration `0003`)
//!
//! Migration 3 converts the content columns of existing rows in place and
//! renames them, in one transaction under an `ACCESS EXCLUSIVE` lock on the
//! messages and conversations tables: nothing sees it half done, and when
//! it fails it changes nothing. Existing rows keep their content byte for
//! byte: a NUL that an older revision stored as U+FFFD stays U+FFFD, the
//! original is gone. The key/value table is unchanged. In this order:
//!
//! 1. **Back up** the messages and conversations tables of every table
//!    prefix. The only way back is a restore: an older revision's
//!    [`migrate`] refuses the upgraded database (it does not know migration
//!    3). A restore loses what was recorded after the upgrade: webhooks the
//!    upgraded instances acknowledged are not delivered again, and replies
//!    sent meanwhile reached the customer but leave the history.
//! 2. **Stop every instance of the older revision that writes to these
//!    tables** (webhook receivers, anything calling `Inbox::send`).
//!    Stopping the webhook receivers pauses every consumer of those
//!    webhooks, not only the inbox (OTP delivery statuses,
//!    `PARTNER_REMOVED` revocations): Meta redelivers what failed with its
//!    own backoff, for up to 7 days, and that backoff decides how long the
//!    backlog takes once you are back. An older instance left running
//!    cannot corrupt anything, but it fails: every one of its inbox
//!    statements that touches content names a column that no longer
//!    exists, so its webhooks answer 500 (Meta redelivers them, to the
//!    upgraded instances), its inbox reads fail, and a reply it sends
//!    reaches the customer but is not recorded (it logs "message sent but
//!    not recorded").
//! 3. **Find and drop the objects of your own on the content columns**
//!    (`kind`, `text`, `payload` and `error` of `wa_messages`, `last_text`
//!    of `wa_conversations`). This query lists them, with every trigger on
//!    the two tables and every function whose body names them (for another
//!    prefix, replace `wa_messages` and `wa_conversations`); on the
//!    adapter's own tables it lists nothing:
//!
//!    ```sql
//!    SELECT pg_describe_object(d.classid, d.objid, d.objsubid) AS object,
//!           d.refobjid::regclass::text AS tbl, a.attname::text AS col
//!    FROM pg_depend d, pg_attribute a
//!    WHERE d.refclassid = 'pg_class'::regclass
//!      AND d.refobjid IN ('wa_messages'::regclass, 'wa_conversations'::regclass)
//!      AND a.attrelid = d.refobjid AND a.attnum = d.refobjsubid
//!      AND a.attname IN ('kind', 'text', 'payload', 'error', 'last_text')
//!      AND NOT (d.classid = 'pg_constraint'::regclass
//!               AND (SELECT contype FROM pg_constraint WHERE oid = d.objid) = 'n')
//!    UNION
//!    SELECT pg_describe_object('pg_trigger'::regclass, t.oid, 0), t.tgrelid::regclass::text, NULL
//!    FROM pg_trigger t
//!    WHERE t.tgrelid IN ('wa_messages'::regclass, 'wa_conversations'::regclass)
//!      AND NOT t.tgisinternal
//!    UNION
//!    SELECT 'function ' || p.oid::regprocedure::text, NULL, NULL
//!    FROM pg_proc p
//!    WHERE p.prosrc ~ '(wa_messages|wa_conversations)'
//!    ORDER BY 1
//!    ```
//!
//!    - **Anything on `payload` or `error`** (an expression or partial
//!      index, a check constraint, a view, a policy, a generated column):
//!      migration 3 refuses to run while one exists, names it, and changes
//!      nothing (its hint points to the upgrade steps of
//!      `wa_adapters::store::postgres`: these, under this module's path
//!      before the rename to meta-whatsapp-rs, which the migration keeps
//!      because sqlx checksums every migration file). An expression that reads a field would survive the
//!      conversion (no existing row holds a NUL) and then fail the insert
//!      of every payload holding one. None of them can be recreated on the
//!      `json` columns.
//!    - **On `kind`, `text` or `last_text`**: a view, rule, materialized
//!      view, policy or generated column, and a trigram (`gin_trgm_ops`,
//!      `gist_trgm_ops`), `text_pattern_ops`, full-text or `lower()` index
//!      make the migration fail, changing nothing. A plain b-tree or hash
//!      index is rebuilt on the bytes and kept (it can be created on a
//!      `*_utf8` column later too).
//!    - **Triggers and functions**: Postgres does not check their bodies,
//!      so the migration succeeds, and a trigger that names a content
//!      column (`NEW.text`, `NEW.payload`) then fails every insert: the
//!      inbox is down and every webhook batch answers 500. Rewrite them
//!      for the new names and types, or drop them.
//! 4. **Run [`migrate`] once, from a one-off job**, rather than from every
//!    instance at startup. The conversion rewrites both tables: 200,006
//!    messages (a 153 MB table) took 1 to 2 seconds on an otherwise idle
//!    Postgres 18 on a local solid-state disk, and reads and writes of both
//!    tables waited for it (the key/value table did not). The lock waits without
//!    limit behind any transaction open on those tables, and every later
//!    query on them queues behind the waiting lock; a role's or server's
//!    `statement_timeout` shorter than the rewrite cancels it (changing
//!    nothing), and a job restarted on failure then loops. Give the job's
//!    connection a `lock_timeout` (it then fails, changing nothing, instead
//!    of stalling the inbox) and no `statement_timeout`:
//!
//!    ```no_run
//!    # async fn job(url: &str) -> Result<(), Box<dyn std::error::Error>> {
//!    use std::str::FromStr;
//!    use meta_whatsapp_adapters::store::postgres::{self, sqlx};
//!
//!    let options = sqlx::postgres::PgConnectOptions::from_str(url)?
//!        .options([("lock_timeout", "10s"), ("statement_timeout", "0")]);
//!    let pool = sqlx::postgres::PgPoolOptions::new()
//!        .max_connections(1)
//!        .connect_with(options)
//!        .await?;
//!    postgres::migrate(&pool).await?; // once per table prefix
//!    # Ok(()) }
//!    ```
//!
//!    Keep free disk for about the size of `wa_messages` and its indexes
//!    (the rewrite writes a new copy before it drops the old one), plus the
//!    WAL it generates. Each [`TablePrefix`] has its own migration history:
//!    run [`migrate_with_prefix`] once for each.
//! 5. **Update SQL of your own** to the new names and types (see "Content
//!    keeps U+0000" above), and recreate what you dropped that still can
//!    be.
//! 6. **Start the new revision.** Its [`migrate`] at startup is then a
//!    no-op.

mod conversation;
mod kv;

/// The `sqlx` this adapter is built against — `PgPool` is part of its API,
/// so build pools with this re-export rather than pinning sqlx yourself.
pub use sqlx;

use meta_whatsapp_core::error::StorageError;
use sqlx::PgPool;
use sqlx::migrate::{Migration, Migrator};
use sqlx::{AssertSqlSafe, SqlSafeStr};

/// The table prefix, shared with the SQLite adapters since roadmap L8
/// (`store::TablePrefix`); still named here, where it was first defined.
pub use super::TablePrefix;
pub use conversation::PostgresConversationStore;
pub use kv::PostgresKvStore;

/// The migrations, embedded at compile time. They are templates: each
/// statement names its objects with a placeholder that [`migrate_with_prefix`]
/// replaces with the prefix before running them.
///
/// Stable, byte for byte: sqlx records each file's checksum, so an edit to
/// an applied migration (a comment included) makes `migrate` refuse every
/// database it ran on. They predate the rename to meta-whatsapp-rs and keep
/// the names of their time (docs/architecture.md § "Stable identifiers").
static MIGRATIONS: Migrator = sqlx::migrate!("./migrations");

/// Create or upgrade the tables with the default `wa_` prefix. Idempotent and
/// safe to run from several instances at once (sqlx takes an advisory lock).
pub async fn migrate(pool: &PgPool) -> Result<(), StorageError> {
    migrate_with_prefix(pool, &TablePrefix::DEFAULT).await
}

/// Create or upgrade the tables for `prefix`. Each prefix keeps its own
/// migration history in `<prefix>sqlx_migrations`.
pub async fn migrate_with_prefix(pool: &PgPool, prefix: &TablePrefix) -> Result<(), StorageError> {
    let mut migrator = Migrator::with_migrations(migrations(prefix));
    migrator.dangerous_set_table_name(prefix.table("sqlx_migrations"));
    migrator.run(pool).await.map_err(backend)
}

/// The migrations for `prefix`, as [`migrate_with_prefix`] runs them (and
/// sqlx records their checksums).
fn migrations(prefix: &TablePrefix) -> Vec<Migration> {
    MIGRATIONS
        .iter()
        .map(|m| {
            // Safe to splice: the prefix is validated (see `TablePrefix`)
            // and the rest is this crate's own SQL.
            let sql = AssertSqlSafe(prefix.render(m.sql.as_str()));
            Migration::new(
                m.version,
                m.description.clone(),
                m.migration_type,
                sql.into_sql_str(),
                m.no_tx,
            )
        })
        .collect()
}

/// Wrap a sqlx (or migration) failure as the opaque storage leaf.
fn backend(error: impl std::error::Error + Send + Sync + 'static) -> StorageError {
    StorageError::Backend(anyhow::Error::new(error))
}

/// A `u64` count/limit as a Postgres `BIGINT`, saturating.
fn to_i64(n: impl TryInto<i64>) -> i64 {
    n.try_into().unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;
    use crate::store::table_prefix::MAX_PREFIX_LEN;
    use crate::store::table_prefix::PLACEHOLDER;

    /// What a database migrated before the rename to meta-whatsapp-rs
    /// holds: the default prefix's table names, and the checksum sqlx
    /// recorded for each migration (SHA-384 of its SQL with the default
    /// prefix, as `migrate` ran it). An edit to a migration file, a comment
    /// included, or to the default prefix makes `migrate` refuse such a
    /// database ("previously applied but has been modified") or miss its
    /// tables, and fails here.
    #[test]
    fn the_default_tables_and_migration_checksums_are_pinned() {
        let default = TablePrefix::DEFAULT;
        // `\x77` is `w`: spelled so that a search-and-replace of the prefix
        // cannot rewrite this pin along with the code.
        assert_eq!(
            [
                "kv",
                "messages",
                "conversations",
                "window_events",
                "thread_owners",
                "synced_contacts",
                "identity_links",
                "sqlx_migrations"
            ]
            .map(|t| default.table(t)),
            [
                "\x77a_kv",
                "\x77a_messages",
                "\x77a_conversations",
                "\x77a_window_events",
                "\x77a_thread_owners",
                "\x77a_synced_contacts",
                "\x77a_identity_links",
                "\x77a_sqlx_migrations"
            ]
        );
        let recorded: Vec<(i64, String)> = migrations(&default)
            .iter()
            .map(|m| {
                let hex = m.checksum.iter().fold(String::new(), |mut hex, b| {
                    write!(hex, "{b:02x}").unwrap();
                    hex
                });
                (m.version, hex)
            })
            .collect();
        assert_eq!(recorded, PINNED_CHECKSUMS.map(|(v, h)| (v, h.to_owned())));
    }

    /// `(version, SHA-384 hex)` of every migration under the default
    /// prefix. A new migration adds a line; an existing line never changes.
    const PINNED_CHECKSUMS: [(i64, &str); 5] = [
        (
            1,
            "67378b1ee4f8340fac500d4cbb845aaf2cd910d6971daf6737ee66d5ca0d3c49cf5eab437ce50e562cb10bd4405795b6",
        ),
        (
            2,
            "2fac32627e26566cacb52ad38cc6b6fd4785e8df5832e125bf9238d800c58cdcee373683e82f2673d171cf5613c9dd9c",
        ),
        (
            3,
            "7f7d081efba61c1cfb5e4a4ec1a26fe93439ef0c39d2cb05b2bd843647bac0e83ad67378d570bf26a6344a606fe8d080",
        ),
        (
            4,
            "507506d34ea4f3bceac2d8db41849ac7ea8967145cdf3e775bce49b021a7818b3d9be6cfd6af4ac2a711cf350d06b675",
        ),
        (
            5,
            "8cd4c637c5b45c2cd3242700c35ea9c9e48ab83c8956b9e45f8fd08d4ff7c3e2993825c48358d42daf4155484aed8d6b",
        ),
    ];

    #[test]
    fn longest_derived_identifier_fits_postgres_limit() {
        let prefix = TablePrefix::new("a".repeat(MAX_PREFIX_LEN)).unwrap();
        for m in MIGRATIONS.iter() {
            let sql = prefix.render(m.sql.as_str());
            for word in sql.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
                if word.starts_with(prefix.as_str()) {
                    assert!(word.len() <= 63, "`{word}` exceeds 63 bytes");
                }
            }
        }
        assert!(prefix.table("sqlx_migrations").len() <= 63);
    }

    #[test]
    fn every_migration_is_prefixed() {
        for m in MIGRATIONS.iter() {
            let sql = m.sql.as_str();
            assert!(
                sql.contains(PLACEHOLDER),
                "migration {} uses the prefix",
                m.version
            );
            // A function's body is statements: checked as the statement
            // files are, and left out of the DDL checks below (its joins
            // say ` ON ` too).
            let (sql, bodies) = split_function_bodies(sql);
            for body in &bodies {
                assert_statement_is_prefixed(&format!("migration {}", m.version), body);
            }
            let sql = sql.as_str();
            for stmt in [
                "CREATE TABLE ",
                "CREATE INDEX ",
                "CREATE SEQUENCE ",
                " ON ",
                "ALTER TABLE ",
                "LOCK TABLE ",
            ] {
                for (i, _) in sql.match_indices(stmt) {
                    let rest = &sql[i + stmt.len()..];
                    assert!(
                        rest.starts_with(PLACEHOLDER),
                        "migration {}: `{stmt}` not followed by the prefix placeholder",
                        m.version
                    );
                }
            }
        }
    }

    /// The function bodies (`$$ … $$`) of a migration, and the migration
    /// without them.
    fn split_function_bodies(sql: &str) -> (String, Vec<String>) {
        let mut parts = sql.split("$$");
        let mut outside = parts.next().unwrap_or_default().to_owned();
        let mut bodies = Vec::new();
        while let (Some(body), Some(rest)) = (parts.next(), parts.next()) {
            bodies.push(body.to_owned());
            outside.push_str(rest);
        }
        (outside, bodies)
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

    /// Every table a statement template reads or writes is named through
    /// the prefix placeholder: what follows `FROM`, `JOIN`, `USING`,
    /// `INSERT INTO` and `UPDATE` (not `FOR UPDATE`, `DO UPDATE`) is a
    /// prefixed name, a CTE of the statement, a subquery, `LATERAL` or
    /// `unnest`; every `::regclass` and `nextval` names a prefixed object.
    /// After rendering, no brace-wrapped placeholder is left.
    fn assert_statement_is_prefixed(name: &str, template: &str) {
        let sql = words(template);
        let tokens: Vec<&str> = sql.split(' ').collect();
        let word = |t: &str| -> String {
            t.chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect()
        };
        let mut ctes = Vec::new();
        for (i, t) in tokens.iter().enumerate() {
            let next = tokens.get(i + 1).copied().unwrap_or_default();
            let after = tokens.get(i + 2).copied().unwrap_or_default();
            if *t == "AS"
                && (next.starts_with('(') || (next == "MATERIALIZED" && after.starts_with('(')))
            {
                ctes.push(word(tokens[i - 1]));
            }
        }
        for (i, t) in tokens.iter().enumerate() {
            let previous = if i == 0 { "" } else { tokens[i - 1] };
            let checked = match *t {
                "FROM" | "JOIN" | "USING" => true,
                "INTO" => previous == "INSERT",
                "UPDATE" => previous != "FOR" && previous != "DO",
                _ => false,
            };
            if !checked {
                continue;
            }
            let next = tokens.get(i + 1).copied().unwrap_or_default();
            let ok = next.starts_with(PLACEHOLDER)
                || next.starts_with('(')
                || next == "LATERAL"
                || next.to_ascii_lowercase().starts_with("unnest(")
                || ctes.contains(&word(next));
            assert!(ok, "{name}: `{t} {next}` names a table without the prefix");
        }
        for (i, _) in sql.match_indices("::regclass") {
            let quoted = sql[..i].rsplit('\'').nth(1).unwrap_or_default();
            assert!(
                quoted.starts_with(PLACEHOLDER),
                "{name}: a `::regclass` without the prefix"
            );
        }
        for (i, _) in sql.match_indices("nextval('") {
            assert!(
                sql[i + "nextval('".len()..].starts_with(PLACEHOLDER),
                "{name}: a sequence without the prefix"
            );
        }
        let rendered = TablePrefix::DEFAULT.render(template);
        for (i, _) in rendered.match_indices('{') {
            let rest = &rendered[i + 1..];
            let inner: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            assert!(
                inner.is_empty() || !rest[inner.len()..].starts_with('}'),
                "{name}: `{{{inner}}}` is left after rendering"
            );
        }
    }

    /// Every statement file under `sql/postgres/`, as `(path, text)`.
    fn statement_files() -> Vec<(String, String)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sql/postgres");
        let mut files = Vec::new();
        for area in std::fs::read_dir(&root).unwrap() {
            let area = area.unwrap().path();
            for file in std::fs::read_dir(&area).unwrap() {
                let file = file.unwrap().path();
                let relative = file.strip_prefix(&root).unwrap().display().to_string();
                assert!(
                    file.extension().is_some_and(|e| e == "sql"),
                    "{relative}: not a .sql file"
                );
                files.push((relative, std::fs::read_to_string(&file).unwrap()));
            }
        }
        files.sort();
        files
    }

    /// Every statement the Postgres adapters run is a file under
    /// `sql/postgres/<area>/`, embedded by its module, that names every
    /// table through the prefix placeholder and starts with a comment
    /// saying what it does.
    #[test]
    fn every_statement_is_a_prefixed_file_the_adapters_embed() {
        let sources = [
            ("kv", include_str!("kv.rs")),
            ("conversation", include_str!("conversation.rs")),
        ];
        let files = statement_files();
        assert!(files.len() > 40, "{} statement files", files.len());
        for (path, sql) in &files {
            assert!(sql.starts_with("-- "), "{path}: starts with its comment");
            assert_statement_is_prefixed(path, sql);
            let (area, file) = path.split_once('/').unwrap();
            let stem = file.trim_end_matches(".sql");
            let (_, source) = sources
                .iter()
                .find(|(a, _)| *a == area)
                .unwrap_or_else(|| panic!("{path}: no module for its area"));
            assert!(
                source.contains(&format!("sql/postgres/{area}/{stem}.sql"))
                    || source.contains(&format!("statement!(\"{stem}\")")),
                "{path}: embedded by its module"
            );
        }
    }

    /// The checker refuses what it must.
    #[test]
    fn the_prefix_check_refuses_a_bare_table() {
        for bad in [
            "-- x\nSELECT 1 FROM wa_kv",
            "-- x\nWITH a AS (SELECT 1) DELETE FROM kv USING a",
            "-- x\nINSERT INTO messages VALUES (1)",
            "-- x\nUPDATE {prefix}kv SET v = 1 FROM other",
            "-- x\nSELECT nextval('kv_version_seq')",
            "-- x\nSELECT pg_advisory_xact_lock('wa_messages'::regclass::oid::int4, 0)",
            "-- x\nSELECT 1 FROM {prefix}kv WHERE {other}",
        ] {
            let refused = std::panic::catch_unwind(|| assert_statement_is_prefixed("bad", bad));
            assert!(refused.is_err(), "{bad:?} must be refused");
        }
        assert_statement_is_prefixed(
            "good",
            "-- x\nWITH lock AS MATERIALIZED (SELECT 1), t AS (SELECT 1 FROM unnest($1::text[])) \
             UPDATE {prefix}kv AS k SET v = '{}' FROM t JOIN lock ON true \
             WHERE k.v IN (SELECT 1 FROM {prefix}kv FOR UPDATE)",
        );
    }

    /// The functions a migration creates, by name without the prefix, or
    /// why it is refused: a migration only adds functions, named
    /// `{prefix}<area>_<op>_v<n>`. Replicas of two releases run side by
    /// side, and the previous one still calls its functions, so a change is
    /// a new version beside the old one, never a replacement, an alteration
    /// or a drop.
    fn added_functions(migration: &str) -> Result<Vec<String>, String> {
        let (outside, _) = split_function_bodies(migration);
        let sql = words(&outside);
        // Same length: only ASCII letters change.
        let upper = sql.to_ascii_uppercase();
        for refused in ["CREATE OR REPLACE", "DROP FUNCTION", "ALTER FUNCTION"] {
            if upper.contains(refused) {
                return Err(refused.to_owned());
            }
        }
        let mut names = Vec::new();
        for (i, _) in upper.match_indices("CREATE FUNCTION ") {
            let rest = &sql[i + "CREATE FUNCTION ".len()..];
            let name = rest
                .strip_prefix(PLACEHOLDER)
                .ok_or_else(|| format!("an unprefixed function: {rest}"))?;
            let name: String = name
                .chars()
                .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_')
                .collect();
            let (base, version) = name.rsplit_once("_v").unwrap_or_default();
            if !(base.contains('_')
                && !version.is_empty()
                && version.bytes().all(|b| b.is_ascii_digit()))
            {
                return Err(format!("`{name}` is not <area>_<op>_v<n>"));
            }
            names.push(name);
        }
        Ok(names)
    }

    #[test]
    fn functions_are_only_added_under_versioned_names() {
        let mut names = Vec::new();
        for m in MIGRATIONS.iter() {
            let added = added_functions(m.sql.as_str())
                .unwrap_or_else(|why| panic!("migration {}: {why}", m.version));
            names.extend(added);
        }
        assert_eq!(names, ["conversation_purge_v1", "conversation_trim_v1"]);
        for refused in [
            "CREATE OR REPLACE FUNCTION {prefix}conversation_purge_v1() RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;",
            "create or replace function {prefix}conversation_purge_v1() returns int language sql as $$ SELECT 1 $$;",
            "DROP FUNCTION {prefix}conversation_purge_v1;",
            "ALTER FUNCTION {prefix}conversation_purge_v1() RENAME TO x;",
            "CREATE FUNCTION conversation_purge_v2() RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;",
            "CREATE FUNCTION {prefix}conversation_purge() RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;",
            "CREATE FUNCTION {prefix}purge_v2() RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;",
            "create function conversation_purge_v2() returns int language sql as $$ SELECT 1 $$;",
        ] {
            assert!(added_functions(refused).is_err(), "{refused}");
        }
        assert_eq!(
            added_functions(
                "-- CREATE OR REPLACE is only a word here\n\
                 CREATE FUNCTION {prefix}conversation_purge_v2() RETURNS int LANGUAGE sql \
                 AS $$ SELECT 1 $$;"
            ),
            Ok(vec!["conversation_purge_v2".to_owned()])
        );
    }
}
