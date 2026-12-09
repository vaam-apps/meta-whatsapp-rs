//! [`PgEventStore`]: the event outbox on Postgres (`wa_server_events` and
//! `wa_server_event_streams`, migration 3).
//!
//! **One stream of sequences per tenant.** An insert draws its sequence by
//! incrementing its stream's row of `wa_server_event_streams` (the tenant's
//! id, or `''` for operator-only rows) and holds that row's lock until it
//! commits: a stream's inserts commit one at a time, in sequence order, so
//! a poll that saw sequence `n` of a tenant saw every event of the tenant
//! before it and never moves past one still in flight. Different tenants'
//! inserts do not wait for each other.
//!
//! **A tenant's events never outlive it.** `tenant_id` references the
//! tenant with `ON DELETE CASCADE`, and deleting a tenant also records its
//! stream purged through its last sequence (`PgStore::delete_tenant`), in
//! the deleting transaction: a tenant created later with the same id polls
//! none of them, and its sequences go on after them.
//!
//! **The insert checks the routing again**, as the port requires
//! ([`RouteGuard`]). An insert routed to a tenant keeps that tenant only
//! while the binding it was routed by ([`GuardedBinding`]: the number,
//! under the WABA it was bound under; else the WABA) still names it and
//! that WABA's binding, as it is then, is one the event may reach
//! ([`RouteGuard::admits`], as `wa_server_event_insert_v1` writes it in SQL): for an
//! event Meta dated ([`RouteGuard::not_after`]), the binding began by its
//! second (`attached_at < to_timestamp(n + 1)`, `n` the event's Unix
//! second), or, when the WABA had a previous tenant
//! (`previous_tenant_unbound_at` set: migration 4), in a second before it
//! by the skew margin (`attached_at < to_timestamp(n - margin)`); for an
//! undated one after a move, the previous tenant left by the guard's
//! `undated_moved_by` (roadmap S2b). It reads the binding under a `FOR KEY
//! SHARE` lock that holds off an unbinding (and so the tenant's deletion)
//! until the insert commits. So an event routed just before its WABA moved
//! to another tenant, or before its tenant was unbound, deleted, created
//! again under the same id and bound again (a move too: the tombstone
//! forgets a deleted tenant), is recorded operator-only, never shown to
//! the new tenant; so is a row with a tenant and no guard.
//!
//! **Keyless events hold their dedup key for an hour.** A row with a
//! `dedup_until` gives its key up to a later occurrence received at or
//! after it (both on the webhook pipeline's clock, never the database's),
//! in the inserting transaction; a row without one holds its key until it
//! is purged.
//!
//! **A page reads no more data than it answers.** The page's rows are
//! chosen from their sizes (`data_bytes`) first, then only those rows'
//! data is read.
//!
//! **A row keeps the media id it records as received** (roadmap M2e,
//! migration 7): `media_id`, set at insert from the core's
//! `NewEvent::received_media`, and found by the partial index
//! `wa_server_events_media_idx` on `(media_id, created_at)`
//! ([`Outbox::received_media`]: read in order, up to its limit, whatever
//! the column's statistics). A row a replica of the release before it
//! inserted has none.
//!
//! **A row keeps the identifiers its event names its customers by**
//! (roadmap M2f, migration 8): `contacts`, set at insert from the core's
//! `NewEvent::contacts` (`NULL` when it names none), and found by the
//! partial GIN index `wa_server_events_contacts_idx`
//! ([`Outbox::erase_contacts`]: an overlap, the tenant read by
//! `tenant_id`, which no other index leads with, so the plan is that index
//! or a scan, whatever the column's statistics). A row a replica of a
//! release before it inserted has none.
//!
//! **Each statement is a file** of this crate's `sql/events/`, its header
//! saying what it does. The insert is one call (`insert.sql`) of migration
//! 12's `wa_server_event_insert_v1` (`migrations/0012_store_functions.sql`),
//! which runs what its transaction ran, statement by statement: the dedup
//! key given up, then the guarded insert, under a `lock_timeout` of 2 s.

use std::time::Duration;

use async_trait::async_trait;
use meta_whatsapp_rs::adapters::store::postgres::sqlx::postgres::PgRow;
use meta_whatsapp_rs::adapters::store::postgres::sqlx::{self, PgPool, Row};
use meta_whatsapp_rs::core::error::StorageError;
use meta_whatsapp_rs::core::ids::{MediaId, PhoneNumberId, WabaId};
use time::OffsetDateTime;

use meta_whatsapp_server_core::model::TenantId;
use meta_whatsapp_server_core::outbox::{
    EventHeader, EventPage, EventQuery, GuardedBinding, HeaderPage, HeaderQuery, NewEvent, Outbox,
    RECEIVED_MEDIA_ROWS, ReceivedMedia, RouteGuard, StoredEvent,
};
use meta_whatsapp_server_core::store::StoreResult;

use crate::sql;

/// Every log line of the Postgres outbox: the target of the module it was
/// in before roadmap S7 split the crates (an operator's filters name it).
const LOG_TARGET: &str = "meta_whatsapp_server::store::events_postgres";

/// The outbox on Postgres. Cheap to clone.
#[derive(Clone)]
pub struct PgEventStore {
    pool: PgPool,
}

impl std::fmt::Debug for PgEventStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PgEventStore").finish_non_exhaustive()
    }
}

impl PgEventStore {
    /// The outbox on `pool`, whose database `migrate` has run on.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn backend(error: impl std::error::Error + Send + Sync + 'static) -> StorageError {
    StorageError::Backend(anyhow::Error::new(error))
}

/// Contention is the library's typed `StorageError::Busy`: a lock wait
/// past `lock_timeout` (SQLSTATE 55P03), and a transaction Postgres
/// aborted for another's sake (40001 `serialization_failure`, 40P01
/// `deadlock_detected`). Nothing was written; trying again may succeed.
pub(super) fn busy_or_backend(error: sqlx::Error) -> StorageError {
    let contention = error
        .as_database_error()
        .and_then(sqlx::error::DatabaseError::code)
        .is_some_and(|code| matches!(code.as_ref(), "55P03" | "40001" | "40P01"));
    if contention {
        StorageError::Busy
    } else {
        backend(error)
    }
}

fn corrupt(column: &'static str) -> StorageError {
    StorageError::Backend(anyhow::anyhow!("unreadable value in column `{column}`"))
}

fn get<'r, T>(row: &'r PgRow, column: &'static str) -> StoreResult<T>
where
    T: sqlx::Decode<'r, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    row.try_get(column).map_err(backend)
}

/// The event of a page row, `None` for the row of an empty page.
fn event_row(row: &PgRow) -> StoreResult<Option<StoredEvent>> {
    let Some(sequence) = get::<Option<i64>>(row, "sequence")? else {
        return Ok(None);
    };
    let tenant = get::<Option<String>>(row, "tenant_id")?
        .map(|t| TenantId::parse(&t).ok_or_else(|| corrupt("tenant_id")))
        .transpose()?;
    Ok(Some(StoredEvent {
        sequence,
        id: get::<Option<String>>(row, "id")?.ok_or_else(|| corrupt("id"))?,
        tenant,
        phone_number_id: get::<Option<String>>(row, "phone_number_id")?
            .map(PhoneNumberId::new_unchecked),
        waba_id: get::<Option<String>>(row, "waba_id")?.map(WabaId::new_unchecked),
        event_type: get::<Option<String>>(row, "event_type")?
            .ok_or_else(|| corrupt("event_type"))?,
        data: get::<Option<String>>(row, "data")?.ok_or_else(|| corrupt("data"))?,
        created_at: get::<Option<OffsetDateTime>>(row, "created_at")?
            .ok_or_else(|| corrupt("created_at"))?,
    }))
}

fn i64_of(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

#[async_trait]
impl Outbox for PgEventStore {
    async fn insert(&self, event: &NewEvent) -> StoreResult<Option<i64>> {
        let data_bytes = i32::try_from(event.data.len())
            .map_err(|_| StorageError::Backend(anyhow::anyhow!("an event over 2 GiB")))?;
        // `NULL` for an event that names nobody (outside the partial index).
        let contacts = Some(event.contacts()).filter(|contacts| !contacts.is_empty());
        // The tenant the insert checks: only a routed one with its guard
        // (a tenant without a guard is operator-only).
        let (guarded, guard) = match (&event.tenant, &event.route_guard) {
            (Some(tenant), Some(guard)) => (Some(tenant.as_str()), Some(guard)),
            _ => (None, None),
        };
        let (guard_number, guard_waba) = match guard.map(|guard| &guard.binding) {
            Some(GuardedBinding::Number {
                phone_number_id,
                waba_id,
            }) => (Some(phone_number_id.as_str()), Some(waba_id.as_str())),
            Some(GuardedBinding::Waba(waba_id)) => (None, Some(waba_id.as_str())),
            None => (None, None),
        };
        // The guard's rules, as the core computes them (`RouteGuard`): for a
        // dated event, the second its binding must have begun before,
        // without a previous tenant ($9) and with one ($13); for an undated
        // one, the instant a previous tenant must have left by ($14, none
        // under `CurrentHolder`).
        let bounds = guard.and_then(RouteGuard::dated_bounds);
        let undated_moved_by = guard.and_then(|guard| guard.after_move.undated_moved_by);
        // One call (`sql/events/insert.sql`): a keyless event's earlier
        // occurrence whose dedup window ended (both on the webhook
        // pipeline's clock) gives the key up ($2 and $17), then the guarded
        // insert, in one transaction. Contention anywhere in it is `Busy`.
        let inserted: Option<(i64, Option<String>)> = sqlx::query_as(sql::events::INSERT)
            .bind(&event.id)
            .bind(event.dedup_key.as_deref())
            .bind(guarded)
            .bind(event.phone_number_id.as_ref().map(PhoneNumberId::as_str))
            .bind(event.waba_id.as_ref().map(WabaId::as_str))
            .bind(&event.event_type)
            .bind(&event.data)
            .bind(data_bytes)
            .bind(bounds.map(|b| b.first_onboarding))
            .bind(event.dedup_window.map(|window| window.until))
            .bind(guard_number)
            .bind(guard_waba)
            .bind(bounds.map(|b| b.after_move))
            .bind(undated_moved_by)
            .bind(event.received_media().map(MediaId::into_inner))
            .bind(contacts)
            .bind(event.dedup_window.map(|window| window.now))
            .fetch_optional(&self.pool)
            .await
            .map_err(busy_or_backend)?;
        let Some((sequence, tenant)) = inserted else {
            return Ok(None);
        };
        if event.tenant.is_some() && tenant.is_none() {
            tracing::warn!(
                target: LOG_TARGET,
                sequence,
                event_type = %event.event_type,
                "an event's tenant lost the binding it was routed by while it was recorded \
                 (or holds it again, bound after the event): kept operator-only"
            );
        }
        Ok(Some(sequence))
    }

    async fn page(&self, query: &EventQuery) -> StoreResult<EventPage> {
        // One statement, so the rows and the stream's bounds come from one
        // snapshot. The rows are chosen from their sizes; only theirs are
        // read in full.
        //
        // Cost: the window's frame ends at the current row and needs no
        // partition size, so it streams over the primary key's order and
        // the `LIMIT` stops the scan. A page reads its own rows, with or
        // without `after` (EXPLAIN ANALYZE on Postgres 18: 52 index rows of
        // a 300 000-event stream, a first poll included). A filter reads
        // on until it has filled the page, the whole stream past `after` at
        // worst (a first poll whose filter matches nothing), once:
        // `next_after` then moves to the stream's high water. Keep both
        // properties if this query changes: no `PARTITION BY`, no window
        // function that needs the partition's end (`ntile`,
        // `percent_rank`, …).
        let rows = sqlx::query(sql::events::PAGE)
            .bind(query.tenant.as_str())
            .bind(query.after)
            .bind(query.types.as_deref())
            .bind(query.phone_number_id.as_ref().map(PhoneNumberId::as_str))
            .bind(i64_of(query.limit))
            .bind(i64_of(query.max_bytes))
            .fetch_all(&self.pool)
            .await
            .map_err(backend)?;
        let first = rows.first().ok_or_else(|| corrupt("purged_through"))?;
        let purged_through: i64 = get(first, "purged_through")?;
        let high_water: i64 = get(first, "high_water")?;
        let more: bool = get(first, "more")?;
        let mut events = Vec::with_capacity(rows.len());
        for row in &rows {
            if let Some(event) = event_row(row)? {
                events.push(event);
            }
        }
        Ok(EventPage {
            events,
            more,
            purged_through,
            high_water,
        })
    }

    async fn headers_after(&self, query: &HeaderQuery) -> StoreResult<HeaderPage> {
        // Roadmap M2l. One statement (one snapshot with the bounds), and
        // only the columns a header names: `data` (a jsonb, stored out of
        // line once large) is never selected, so its pages are not read.
        // One row more than `limit` tells `more`; the scan streams over
        // the primary key's order and the `LIMIT` stops it.
        let rows = sqlx::query(sql::events::HEADERS_AFTER)
            .bind(query.tenant.as_str())
            .bind(query.after)
            .bind(query.types.as_deref())
            .bind(i64_of(query.limit))
            .fetch_all(&self.pool)
            .await
            .map_err(backend)?;
        let first = rows.first().ok_or_else(|| corrupt("purged_through"))?;
        let purged_through: i64 = get(first, "purged_through")?;
        let high_water: i64 = get(first, "high_water")?;
        let mut headers = Vec::with_capacity(rows.len());
        for row in &rows {
            let Some(sequence) = get::<Option<i64>>(row, "sequence")? else {
                continue;
            };
            headers.push(EventHeader {
                sequence,
                id: get(row, "id")?,
                tenant: get::<Option<String>>(row, "tenant_id")?
                    .map(|t| TenantId::parse(&t).ok_or_else(|| corrupt("tenant_id")))
                    .transpose()?,
                event_type: get(row, "event_type")?,
            });
        }
        let more = headers.len() > query.limit;
        headers.truncate(query.limit);
        Ok(HeaderPage {
            headers,
            more,
            purged_through,
            high_water,
        })
    }

    async fn get(&self, tenant: &TenantId, id: &str) -> StoreResult<Option<StoredEvent>> {
        // By the unique `id`, and in the tenant's own stream only: another
        // tenant's row, or an operator-only one (`tenant_id` NULL), is not
        // read.
        let row = sqlx::query(sql::events::GET)
            .bind(id)
            .bind(tenant.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(backend)?;
        row.as_ref().map(event_row).transpose().map(Option::flatten)
    }

    async fn purge(&self, older_than: Duration) -> StoreResult<u64> {
        // No lock of its own (housekeeping holds its turn): two purges at
        // once delete a row once (the second finds it gone), and
        // `purged_through` only moves forward (`GREATEST`).
        let millis = i64::try_from(older_than.as_millis()).unwrap_or(i64::MAX);
        // Per stream, the prefix of sequences up to its newest event past
        // the cutoff: a clock step never leaves an older event behind a
        // purged one.
        let deleted: i64 = sqlx::query_scalar(sql::events::PURGE)
            .bind(millis)
            .fetch_one(&self.pool)
            .await
            .map_err(busy_or_backend)?;
        Ok(u64::try_from(deleted).unwrap_or_default())
    }

    async fn received_media(&self, media_id: &MediaId) -> StoreResult<Vec<ReceivedMedia>> {
        // Every stream's rows, the operator-only ones included, by the
        // partial index on `media_id`: never a scan of the rows' data.
        let limit = i64::try_from(RECEIVED_MEDIA_ROWS).unwrap_or(i64::MAX);
        let rows = sqlx::query(sql::events::RECEIVED_MEDIA)
            .bind(media_id.as_str())
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(backend)?;
        rows.iter()
            .map(|row| {
                Ok(ReceivedMedia {
                    tenant: get::<Option<String>>(row, "tenant_id")?
                        .map(|t| TenantId::parse(&t).ok_or_else(|| corrupt("tenant_id")))
                        .transpose()?,
                    phone_number_id: get::<Option<String>>(row, "phone_number_id")?
                        .map(PhoneNumberId::new_unchecked),
                    received_at: get(row, "created_at")?,
                })
            })
            .collect()
    }

    async fn erase_contacts(
        &self,
        tenant: &TenantId,
        phone_number_id: &PhoneNumberId,
        contacts: &[String],
    ) -> StoreResult<u64> {
        if contacts.is_empty() {
            return Ok(0);
        }
        // The tenant's own rows on the number (never an operator-only
        // one: design D89), by the GIN index on `contacts` (`ERASE_SQL`).
        let deleted = sqlx::query(ERASE_SQL)
            .bind(tenant.as_str())
            .bind(phone_number_id.as_str())
            .bind(contacts)
            .execute(&self.pool)
            .await
            .map_err(busy_or_backend)?
            .rows_affected();
        Ok(deleted)
    }
}

/// [`Outbox::erase_contacts`]'s statement, `sql/events/erase_contacts.sql`:
/// `$1` the tenant, `$2` the number, `$3` the identities. The tenant's own
/// rows only: `tenant_id = $1` never matches an operator-only row
/// (`NULL`). The tenant is read by `tenant_id` (no index leads with it),
/// not `stream` (the primary key's first column), so that the planner's
/// only index is `wa_server_events_contacts_idx`. Public for the live test
/// that pins its plan.
pub const ERASE_SQL: &str = sql::events::ERASE_CONTACTS;
