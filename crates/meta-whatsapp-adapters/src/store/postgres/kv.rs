//! [`KvStore`] on Postgres.
//!
//! Every operation is **one statement**, so atomicity comes from Postgres
//! row locking rather than from a transaction we manage:
//!
//! - `put` / `put_if_absent` are `INSERT … ON CONFLICT DO UPDATE`; the
//!   conflict arm locks the existing row and (for `put_if_absent`) only
//!   overwrites it when it is a tombstone or expired.
//! - `compare_and_swap` is `UPDATE … WHERE version = $expected AND live`. Under
//!   READ COMMITTED a concurrent writer's update makes Postgres re-check the
//!   `WHERE` against the committed row, so of N racers on one version exactly
//!   one matches.
//!
//! Versions come from one table-wide sequence (see the migration): never
//! reused for any key, even after a delete or a purge. Inside the conflict
//! arm the version is drawn *after* the row lock, so successive versions of
//! a key strictly increase. A delete leaves a tombstone row (value `NULL`)
//! until [`PostgresKvStore::purge_expired`], so a writer that drew a version
//! before a delete still meets a row, takes the conflict arm and re-draws.
//!
//! The statements are files under `crates/meta-whatsapp-adapters/sql/postgres/kv/`
//! (one per operation, embedded at compile time and rendered for the
//! store's [`TablePrefix`] once, when it is built).

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use meta_whatsapp_core::error::StorageError;
use meta_whatsapp_core::store::{Expiry, KvStore, StoreKey, Versioned};
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, PgPool, Row};
use time::OffsetDateTime;

use super::{TablePrefix, backend};

/// `KvStore` over a Postgres pool. Cheap to clone (the pool is shared).
///
/// Expiry uses the **database server's** `now()`; see the
/// [module docs](super#the-database-servers-clock-is-the-clock).
#[derive(Clone)]
pub struct PostgresKvStore {
    pool: PgPool,
    prefix: TablePrefix,
    sql: Arc<Sql>,
}

impl fmt::Debug for PostgresKvStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The pool's options could reveal connection settings; the prefix
        // is all a log line needs.
        f.debug_struct("PostgresKvStore")
            .field("prefix", &self.prefix)
            .finish_non_exhaustive()
    }
}

/// The statements, rendered once per store with its prefix. Each is a file
/// under `crates/meta-whatsapp-adapters/sql/postgres/kv/`, which says what it
/// does and binds.
struct Sql {
    get: Arc<str>,
    put: Arc<str>,
    put_if_absent: Arc<str>,
    cas_set: Arc<str>,
    cas_delete: Arc<str>,
    delete: Arc<str>,
    purge: Arc<str>,
}

/// Longest TTL sent to Postgres: 10 000 years in microseconds. Anything
/// longer already means "never" (it lands after the last instant
/// `OffsetDateTime` represents, which the statements map to "never"), and
/// the cap keeps `now() + ttl` inside Postgres' interval and timestamp
/// ranges — the planner may evaluate that sum while planning, before the
/// `CASE` that would have discarded it.
const MAX_AFTER_US: i64 = 10_000 * 366 * 24 * 3600 * 1_000_000;

impl Sql {
    fn new(prefix: &TablePrefix) -> Self {
        let render = |template: &str| -> Arc<str> { Arc::from(prefix.render(template)) };
        Self {
            get: render(include_str!("../../../sql/postgres/kv/get.sql")),
            put: render(include_str!("../../../sql/postgres/kv/put.sql")),
            put_if_absent: render(include_str!("../../../sql/postgres/kv/put_if_absent.sql")),
            cas_set: render(include_str!("../../../sql/postgres/kv/cas_set.sql")),
            cas_delete: render(include_str!("../../../sql/postgres/kv/cas_delete.sql")),
            delete: render(include_str!("../../../sql/postgres/kv/delete.sql")),
            purge: render(include_str!("../../../sql/postgres/kv/purge.sql")),
        }
    }
}

/// An [`Expiry`] as the `(after_us, at, keep)` parameter triple.
struct ExpiryParams {
    after_us: Option<i64>,
    at: Option<OffsetDateTime>,
    keep: bool,
}

impl ExpiryParams {
    fn new(expiry: Expiry) -> Self {
        match expiry {
            Expiry::Never => Self {
                after_us: None,
                at: None,
                keep: false,
            },
            Expiry::After(d) => Self {
                after_us: Some(after_micros(d)),
                at: None,
                keep: false,
            },
            Expiry::At(t) => Self {
                after_us: None,
                at: Some(t),
                keep: false,
            },
            Expiry::Keep => Self {
                after_us: None,
                at: None,
                keep: true,
            },
        }
    }
}

/// A TTL in whole microseconds (Postgres' resolution), rounded **up** so a
/// sub-microsecond TTL is not dead on arrival, and capped at
/// [`MAX_AFTER_US`] (the statements turn anything past year 9999 into
/// "never").
fn after_micros(d: Duration) -> i64 {
    let micros = d.as_nanos().div_ceil(1_000);
    i64::try_from(micros).map_or(MAX_AFTER_US, |m| m.min(MAX_AFTER_US))
}

/// A version as stored (`BIGINT`) back to the port's `u64`.
fn version(row: &PgRow) -> Result<u64, StorageError> {
    let v: i64 = row.try_get("version").map_err(backend)?;
    u64::try_from(v)
        .map_err(|_| StorageError::Backend(anyhow::anyhow!("negative version {v} in the kv table")))
}

impl PostgresKvStore {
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
        Self { pool, prefix, sql }
    }

    /// The table prefix in use.
    pub fn prefix(&self) -> &TablePrefix {
        &self.prefix
    }

    /// Delete rows that have been dead (deleted or expired) and untouched
    /// for more than ten minutes; returns how many were removed.
    ///
    /// Reads already ignore dead rows, so this is only about disk space:
    /// call it periodically (every few minutes to hourly) in long-running
    /// deployments — webhook dedup markers alone add a row per inbound
    /// message. Dead rows younger than the grace period are kept on purpose:
    /// they stop a write that was already in flight when its key died from
    /// re-creating the key with a *lower* version than the dead one. Versions
    /// are drawn from a table-wide sequence, so removing a row never allows a
    /// version to be reused.
    pub async fn purge_expired(&self) -> Result<u64, StorageError> {
        let done = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.purge)))
            .execute(&self.pool)
            .await
            .map_err(backend)?;
        Ok(done.rows_affected())
    }
}

#[async_trait]
impl KvStore for PostgresKvStore {
    async fn get(&self, key: &StoreKey) -> Result<Option<Versioned>, StorageError> {
        let row = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.get)))
            .bind(key.namespace())
            .bind(key.key())
            .fetch_optional(&self.pool)
            .await
            .map_err(backend)?;
        row.map(|row| {
            Ok(Versioned {
                value: row.try_get("value").map_err(backend)?,
                version: version(&row)?,
                expires_at: row.try_get("expires_at").map_err(backend)?,
            })
        })
        .transpose()
    }

    async fn put(
        &self,
        key: &StoreKey,
        value: Vec<u8>,
        expiry: Expiry,
    ) -> Result<u64, StorageError> {
        let exp = ExpiryParams::new(expiry);
        let row = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.put)))
            .bind(key.namespace())
            .bind(key.key())
            .bind(value)
            .bind(exp.after_us)
            .bind(exp.at)
            .bind(exp.keep)
            .fetch_one(&self.pool)
            .await
            .map_err(backend)?;
        version(&row)
    }

    async fn put_if_absent(
        &self,
        key: &StoreKey,
        value: Vec<u8>,
        expiry: Expiry,
    ) -> Result<Option<u64>, StorageError> {
        // `Keep` on a new record means "never": its parameters are both NULL.
        let exp = ExpiryParams::new(expiry);
        let row = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.put_if_absent)))
            .bind(key.namespace())
            .bind(key.key())
            .bind(value)
            .bind(exp.after_us)
            .bind(exp.at)
            .fetch_optional(&self.pool)
            .await
            .map_err(backend)?;
        row.as_ref().map(version).transpose()
    }

    async fn compare_and_swap(
        &self,
        key: &StoreKey,
        expected: u64,
        new: Option<Vec<u8>>,
        expiry: Expiry,
    ) -> Result<Option<u64>, StorageError> {
        // Versions are BIGINT; a larger `expected` can never match.
        let Ok(expected) = i64::try_from(expected) else {
            return Ok(None);
        };
        let Some(value) = new else {
            let done = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.cas_delete)))
                .bind(key.namespace())
                .bind(key.key())
                .bind(expected)
                .execute(&self.pool)
                .await
                .map_err(backend)?;
            return Ok((done.rows_affected() == 1).then_some(0));
        };
        let exp = ExpiryParams::new(expiry);
        let row = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.cas_set)))
            .bind(key.namespace())
            .bind(key.key())
            .bind(expected)
            .bind(value)
            .bind(exp.after_us)
            .bind(exp.at)
            .bind(exp.keep)
            .fetch_optional(&self.pool)
            .await
            .map_err(backend)?;
        row.as_ref().map(version).transpose()
    }

    async fn delete(&self, key: &StoreKey) -> Result<bool, StorageError> {
        let done = sqlx::query(AssertSqlSafe(Arc::clone(&self.sql.delete)))
            .bind(key.namespace())
            .bind(key.key())
            .execute(&self.pool)
            .await
            .map_err(backend)?;
        Ok(done.rows_affected() == 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ttl_rounds_up_to_microseconds() {
        assert_eq!(after_micros(Duration::from_nanos(1)), 1);
        assert_eq!(after_micros(Duration::from_micros(7)), 7);
        assert_eq!(after_micros(Duration::from_millis(1500)), 1_500_000);
        assert_eq!(after_micros(Duration::ZERO), 0);
    }

    #[test]
    fn absurd_ttl_is_capped_not_an_error_or_a_panic() {
        // The SQL maps anything past year 9999 to "never"; the conformance
        // suite checks that end to end.
        assert_eq!(after_micros(Duration::MAX), MAX_AFTER_US);
        assert_eq!(
            after_micros(Duration::from_hours(20_000 * 365 * 24)),
            MAX_AFTER_US
        );
        let ten_millennia = time::Duration::microseconds(MAX_AFTER_US);
        assert!(ten_millennia > time::Duration::days(10_000 * 365));
    }
}
