//! [`PgWebhookStore`]: webhooks out on Postgres (roadmap M2c;
//! `wa_server_webhook_endpoints` and `wa_server_webhook_deliveries`,
//! migration 9; roadmap M2m: `wa_server_webhook_endpoint_tenants` and the
//! endpoints' `named_tenants` flag, migration 11).
//!
//! - **An endpoint is its tenant's**: every statement names the tenant;
//!   both tables reference the tenant `ON DELETE CASCADE`, and a delivery
//!   its endpoint, so a tenant's or an endpoint's deletion takes them. A
//!   creation counts the tenant's endpoints under a `FOR UPDATE` lock on
//!   the tenant's row, which serializes creations (and the tenant's
//!   deletion) with it.
//! - **A fan-out is once**: it locks the row holding the cursor, the
//!   endpoint's or, for an endpoint of named tenants, that tenant's row,
//!   while the cursor is the value it read (`FOR UPDATE`, then re-checked
//!   by Postgres after a wait), records the deliveries (`ON CONFLICT
//!   (endpoint_id, event_id) DO NOTHING`, each with the tenant of the
//!   stream) and moves the cursor in one transaction.
//! - **Named tenants** (roadmap M2m): an endpoint with `named_tenants`
//!   receives its rows' tenants and no other's, a cursor each; a tenant's
//!   deletion deletes its row and its deliveries (`ON DELETE CASCADE`),
//!   so the endpoint is never widened by it.
//! - **A claim is exclusive**: each tenant's oldest due delivery, locked
//!   `FOR UPDATE SKIP LOCKED`, is leased and stamped with the claim's
//!   token in one statement; a settlement names that token.
//! - Every instant compared is the caller's (the dispatcher's clock).
//! - **Each statement is a file** of this crate's `sql/webhooks/`, its
//!   header saying what it does. A creation, a fan-out and a settlement
//!   are one call each of a function of migration 12
//!   (`wa_server_webhook_endpoint_create_v1`, `wa_server_webhook_fan_out_v1`,
//!   `wa_server_webhook_settle_v1`), which runs what their transactions ran,
//!   in the same order and with the same locks. A change, a rotation, a
//!   ping and a deletion keep their transaction here: the core's rule
//!   (`reached_through_holds`) decides between its statements. So does a
//!   claim, whose endpoints are read from the deliveries it leased.

use std::time::Duration;

use async_trait::async_trait;
use meta_whatsapp_rs::adapters::store::postgres::sqlx::postgres::PgRow;
use meta_whatsapp_rs::adapters::store::postgres::sqlx::{self, PgPool, Row};
use meta_whatsapp_rs::core::error::StorageError;
use time::OffsetDateTime;

use crate::sql;
use meta_whatsapp_server_core::model::{Listing, PageRequest, TenantId};
use meta_whatsapp_server_core::store::{StoreResult, listing};
use meta_whatsapp_server_core::webhooks_out::store::{
    Attempt, ClaimRequest, Claimed, CreateOutcome, EndpointChange, NewDelivery, NewEndpoint,
    Outcome, PendingDeliveries, SealedSecrets, WebhookStore, reached_through_holds,
};
use meta_whatsapp_server_core::webhooks_out::{
    AttemptError, Delivery, DeliveryId, DeliveryStatus, DisabledReason, Endpoint, EndpointId,
    SealedSecret, TenantCursor,
};

/// Webhooks out on Postgres. Cheap to clone.
#[derive(Clone)]
pub struct PgWebhookStore {
    pool: PgPool,
}

impl std::fmt::Debug for PgWebhookStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PgWebhookStore").finish_non_exhaustive()
    }
}

impl PgWebhookStore {
    /// The store on `pool`, migrated.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn backend(error: impl std::error::Error + Send + Sync + 'static) -> StorageError {
    StorageError::Backend(anyhow::Error::new(error))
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

/// An endpoint, as every statement of `sql/webhooks/` that returns one
/// selects it.
fn endpoint_row(row: &PgRow) -> StoreResult<Endpoint> {
    Ok(Endpoint {
        id: EndpointId::parse(&get::<String>(row, "id")?).ok_or_else(|| corrupt("id"))?,
        tenant: TenantId::parse(&get::<String>(row, "tenant_id")?)
            .ok_or_else(|| corrupt("tenant_id"))?,
        // Filled by `fill_tenants` for an endpoint of named tenants.
        tenants: get::<bool>(row, "named_tenants")?.then(Vec::new),
        url: get(row, "url")?,
        types: get(row, "event_types")?,
        enabled: get(row, "enabled")?,
        disabled_reason: get::<Option<String>>(row, "disabled_reason")?
            .as_deref()
            .map(DisabledReason::parse),
        secret: SealedSecret::from_stored(get::<String>(row, "secret")?),
        previous_secret: get::<Option<String>>(row, "previous_secret")?
            .map(SealedSecret::from_stored),
        previous_secret_until: get(row, "previous_secret_until")?,
        cursor: get(row, "cursor")?,
        failing_since: get(row, "failing_since")?,
        created_at: get(row, "created_at")?,
        updated_at: get(row, "updated_at")?,
    })
}

/// A delivery, as every statement of `sql/webhooks/` that returns one
/// selects it.
fn delivery_row(row: &PgRow) -> StoreResult<Delivery> {
    Ok(Delivery {
        id: DeliveryId::parse(&get::<String>(row, "id")?).ok_or_else(|| corrupt("id"))?,
        endpoint: EndpointId::parse(&get::<String>(row, "endpoint_id")?)
            .ok_or_else(|| corrupt("endpoint_id"))?,
        tenant: TenantId::parse(&get::<String>(row, "tenant_id")?)
            .ok_or_else(|| corrupt("tenant_id"))?,
        event_id: get(row, "event_id")?,
        sequence: get(row, "sequence")?,
        event_type: get(row, "event_type")?,
        status: DeliveryStatus::parse(&get::<String>(row, "status")?)
            .ok_or_else(|| corrupt("status"))?,
        attempts: u32::try_from(get::<i32>(row, "attempts")?).unwrap_or(0),
        next_attempt_at: get(row, "next_attempt_at")?,
        give_up_at: get(row, "give_up_at")?,
        last_attempt_at: get(row, "last_attempt_at")?,
        last_status: get::<Option<i32>>(row, "last_status")?.and_then(|s| u16::try_from(s).ok()),
        last_error: get::<Option<String>>(row, "last_error")?
            .as_deref()
            .map(AttemptError::parse),
        last_duration_ms: get::<Option<i32>>(row, "last_duration_ms")?
            .and_then(|d| u32::try_from(d).ok()),
        created_at: get(row, "created_at")?,
    })
}

/// The named tenants of those of `endpoints` that have them, read on
/// `executor` (the transaction that read the endpoints, or the pool).
async fn fill_tenants<'e, E>(executor: E, endpoints: &mut [Endpoint]) -> StoreResult<()>
where
    E: sqlx::PgExecutor<'e>,
{
    let ids: Vec<String> = endpoints
        .iter()
        .filter(|e| e.tenants.is_some())
        .map(|e| e.id.as_str().to_owned())
        .collect();
    if ids.is_empty() {
        return Ok(());
    }
    let rows = sqlx::query(sql::webhooks::ENDPOINT_TENANTS)
        .bind(&ids)
        .fetch_all(executor)
        .await
        .map_err(backend)?;
    for row in &rows {
        let endpoint: String = get(row, "endpoint_id")?;
        let tenant = TenantId::parse(&get::<String>(row, "tenant_id")?)
            .ok_or_else(|| corrupt("tenant_id"))?;
        let cursor: i64 = get(row, "cursor")?;
        if let Some(named) = endpoints
            .iter_mut()
            .find(|e| e.id.as_str() == endpoint)
            .and_then(|e| e.tenants.as_mut())
        {
            named.push(TenantCursor { tenant, cursor });
        }
    }
    Ok(())
}

/// `rows` as endpoints, their named tenants read on `executor`.
async fn endpoints_of<'e, E>(executor: E, rows: &[PgRow]) -> StoreResult<Vec<Endpoint>>
where
    E: sqlx::PgExecutor<'e>,
{
    let mut endpoints = rows
        .iter()
        .map(endpoint_row)
        .collect::<StoreResult<Vec<_>>>()?;
    fill_tenants(executor, &mut endpoints).await?;
    Ok(endpoints)
}

fn after(now: OffsetDateTime, by: Duration) -> OffsetDateTime {
    now.saturating_add(time::Duration::try_from(by).unwrap_or(time::Duration::MAX))
}

impl PgWebhookStore {
    async fn owned(&self, tenant: &TenantId, id: &EndpointId) -> StoreResult<bool> {
        Ok(sqlx::query(sql::webhooks::OWNED)
            .bind(id.as_str())
            .bind(tenant.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(backend)?
            .is_some())
    }
}

/// Lock `tenant`'s endpoint `id`'s row and check that its set of named
/// tenants is `through` (D342): `None` for a missing endpoint or a set
/// that changed, else whether the endpoint has a set. The set is read
/// under the row's lock, so no other change of it slips in before the
/// caller's write in the same transaction.
async fn lock_if_reached(
    tx: &mut sqlx::PgConnection,
    tenant: &TenantId,
    id: &EndpointId,
    through: Option<&[TenantId]>,
) -> StoreResult<Option<bool>> {
    let has_set: Option<bool> = sqlx::query_scalar(sql::webhooks::LOCK_ENDPOINT)
        .bind(id.as_str())
        .bind(tenant.as_str())
        .fetch_optional(&mut *tx)
        .await
        .map_err(backend)?;
    let Some(has_set) = has_set else {
        return Ok(None);
    };
    let current: Option<Vec<TenantCursor>> = if has_set {
        let rows: Vec<String> = sqlx::query_scalar(sql::webhooks::NAMED_TENANT_IDS)
            .bind(id.as_str())
            .fetch_all(&mut *tx)
            .await
            .map_err(backend)?;
        Some(
            rows.iter()
                .map(|t| {
                    TenantId::parse(t)
                        .map(|tenant| TenantCursor { tenant, cursor: 0 })
                        .ok_or_else(|| corrupt("tenant_id"))
                })
                .collect::<StoreResult<Vec<_>>>()?,
        )
    } else {
        None
    };
    if !reached_through_holds(current.as_deref(), through) {
        return Ok(None);
    }
    Ok(Some(has_set))
}

#[async_trait]
impl WebhookStore for PgWebhookStore {
    async fn create_endpoint(
        &self,
        endpoint: &NewEndpoint,
        max: usize,
    ) -> StoreResult<CreateOutcome> {
        // One call (`sql/webhooks/create_endpoint.sql`): migration 12's
        // `wa_server_webhook_endpoint_create_v1` locks the tenant's row
        // `FOR UPDATE` and counts its endpoints, locks the named tenants
        // `FOR SHARE` (a named tenant is not deleted until this commits,
        // and one gone already is refused, nothing created), then inserts
        // the endpoint and its named tenants and reads them back.
        let names: Option<Vec<&str>> = endpoint
            .tenants
            .as_ref()
            .map(|named| named.iter().map(|t| t.tenant.as_str()).collect());
        let cursors: Option<Vec<i64>> = endpoint
            .tenants
            .as_ref()
            .map(|named| named.iter().map(|t| t.cursor).collect());
        let row = sqlx::query(sql::webhooks::CREATE_ENDPOINT)
            .bind(endpoint.id.as_str())
            .bind(endpoint.tenant.as_str())
            .bind(&endpoint.url)
            .bind(&endpoint.types)
            .bind(endpoint.secret.as_stored())
            .bind(endpoint.cursor)
            .bind(endpoint.now)
            .bind(names)
            .bind(cursors)
            .bind(i64::try_from(max).unwrap_or(i64::MAX))
            .fetch_one(&self.pool)
            .await
            .map_err(backend)?;
        match get::<String>(&row, "outcome")?.as_str() {
            "created" => {
                let mut made = endpoint_row(&row)?;
                if let Some(named) = made.tenants.as_mut() {
                    let tenants: Vec<String> =
                        get::<Option<Vec<String>>>(&row, "named_tenant_ids")?.unwrap_or_default();
                    let cursors: Vec<i64> =
                        get::<Option<Vec<i64>>>(&row, "named_cursors")?.unwrap_or_default();
                    if tenants.len() != cursors.len() {
                        return Err(corrupt("named_cursors"));
                    }
                    for (tenant, cursor) in tenants.iter().zip(cursors) {
                        named.push(TenantCursor {
                            tenant: TenantId::parse(tenant).ok_or_else(|| corrupt("tenant_id"))?,
                            cursor,
                        });
                    }
                }
                Ok(CreateOutcome::Created(Box::new(made)))
            }
            "no_such_tenant" => Ok(CreateOutcome::NoSuchTenant),
            "limit_reached" => Ok(CreateOutcome::LimitReached),
            "named_tenant_gone" => Ok(CreateOutcome::NamedTenantGone),
            _ => Err(corrupt("outcome")),
        }
    }

    async fn endpoint(&self, tenant: &TenantId, id: &EndpointId) -> StoreResult<Option<Endpoint>> {
        let rows = sqlx::query(sql::webhooks::ENDPOINT)
            .bind(id.as_str())
            .bind(tenant.as_str())
            .fetch_all(&self.pool)
            .await
            .map_err(backend)?;
        Ok(endpoints_of(&self.pool, &rows).await?.pop())
    }

    async fn endpoints(
        &self,
        tenant: &TenantId,
        page: &PageRequest,
    ) -> StoreResult<Listing<Endpoint>> {
        let rows = sqlx::query(sql::webhooks::ENDPOINTS)
            .bind(tenant.as_str())
            .bind(page.after.as_deref())
            .bind(i64::try_from(page.limit + 1).unwrap_or(i64::MAX))
            .fetch_all(&self.pool)
            .await
            .map_err(backend)?;
        let items = endpoints_of(&self.pool, &rows).await?;
        Ok(listing(items, page.limit, |e| e.id.as_str().to_owned()))
    }

    async fn update_endpoint(
        &self,
        tenant: &TenantId,
        id: &EndpointId,
        change: &EndpointChange,
        now: OffsetDateTime,
    ) -> StoreResult<Option<Endpoint>> {
        let mut tx = self.pool.begin().await.map_err(backend)?;
        let Some(has_set) =
            lock_if_reached(&mut tx, tenant, id, change.reached_through.as_deref()).await?
        else {
            return Ok(None);
        };
        if let (true, Some(set)) = (has_set, &change.tenants) {
            let names: Vec<String> = set.iter().map(|t| t.tenant.as_str().to_owned()).collect();
            // A tenant left out stops: its row first (a fan-out holding it
            // finishes before this goes on), then its pending deliveries.
            sqlx::query(sql::webhooks::DROP_NAMED_TENANTS)
                .bind(id.as_str())
                .bind(&names)
                .execute(&mut *tx)
                .await
                .map_err(backend)?;
            sqlx::query(sql::webhooks::DROP_PENDING_DELIVERIES)
                .bind(id.as_str())
                .bind(&names)
                .execute(&mut *tx)
                .await
                .map_err(backend)?;
            // A tenant added starts at the cursor given; one that does not
            // exist (deleted meanwhile) is left out, never created.
            for added in set {
                sqlx::query(sql::webhooks::ADD_NAMED_TENANT)
                    .bind(id.as_str())
                    .bind(added.tenant.as_str())
                    .bind(added.cursor)
                    .execute(&mut *tx)
                    .await
                    .map_err(backend)?;
            }
        }
        let rows = sqlx::query(sql::webhooks::UPDATE_ENDPOINT)
            .bind(id.as_str())
            .bind(tenant.as_str())
            .bind(change.url.as_deref())
            .bind(change.types.as_deref())
            .bind(change.enabled)
            .bind(now)
            .fetch_all(&mut *tx)
            .await
            .map_err(backend)?;
        let updated = endpoints_of(&mut *tx, &rows).await?.pop();
        tx.commit().await.map_err(backend)?;
        Ok(updated)
    }

    async fn rotate_secret(
        &self,
        tenant: &TenantId,
        id: &EndpointId,
        secret: &SealedSecret,
        previous_until: OffsetDateTime,
        now: OffsetDateTime,
        reached_through: Option<&[TenantId]>,
    ) -> StoreResult<Option<Endpoint>> {
        let mut tx = self.pool.begin().await.map_err(backend)?;
        if lock_if_reached(&mut tx, tenant, id, reached_through)
            .await?
            .is_none()
        {
            return Ok(None);
        }
        let rows = sqlx::query(sql::webhooks::ROTATE_SECRET)
            .bind(id.as_str())
            .bind(tenant.as_str())
            .bind(secret.as_stored())
            .bind(previous_until)
            .bind(now)
            .fetch_all(&mut *tx)
            .await
            .map_err(backend)?;
        let rotated = endpoints_of(&mut *tx, &rows).await?.pop();
        tx.commit().await.map_err(backend)?;
        Ok(rotated)
    }

    async fn all_endpoints(&self, page: &PageRequest) -> StoreResult<Listing<Endpoint>> {
        let rows = sqlx::query(sql::webhooks::ALL_ENDPOINTS)
            .bind(page.after.as_deref())
            .bind(i64::try_from(page.limit + 1).unwrap_or(i64::MAX))
            .fetch_all(&self.pool)
            .await
            .map_err(backend)?;
        // With their named tenants, as every other read of an endpoint.
        let items = endpoints_of(&self.pool, &rows).await?;
        Ok(listing(items, page.limit, |e| e.id.as_str().to_owned()))
    }

    async fn reseal_secrets(
        &self,
        id: &EndpointId,
        expected: &SealedSecrets,
        replacement: &SealedSecrets,
    ) -> StoreResult<bool> {
        // One statement: Postgres re-checks the `WHERE` on the row's
        // newest version after waiting for a concurrent rotation's lock.
        let done = sqlx::query(sql::webhooks::RESEAL_SECRETS)
            .bind(id.as_str())
            .bind(expected.secret.as_stored())
            .bind(expected.previous.as_ref().map(SealedSecret::as_stored))
            .bind(replacement.secret.as_stored())
            .bind(replacement.previous.as_ref().map(SealedSecret::as_stored))
            .execute(&self.pool)
            .await
            .map_err(backend)?;
        Ok(done.rows_affected() > 0)
    }

    async fn delete_endpoint(
        &self,
        tenant: &TenantId,
        id: &EndpointId,
        reached_through: Option<&[TenantId]>,
    ) -> StoreResult<bool> {
        let mut tx = self.pool.begin().await.map_err(backend)?;
        if lock_if_reached(&mut tx, tenant, id, reached_through)
            .await?
            .is_none()
        {
            return Ok(false);
        }
        let done = sqlx::query(sql::webhooks::DELETE_ENDPOINT)
            .bind(id.as_str())
            .bind(tenant.as_str())
            .execute(&mut *tx)
            .await
            .map_err(backend)?;
        tx.commit().await.map_err(backend)?;
        Ok(done.rows_affected() > 0)
    }

    async fn active_endpoints(&self) -> StoreResult<Vec<Endpoint>> {
        let rows = sqlx::query(sql::webhooks::ACTIVE_ENDPOINTS)
            .fetch_all(&self.pool)
            .await
            .map_err(backend)?;
        endpoints_of(&self.pool, &rows).await
    }

    async fn fan_out(
        &self,
        endpoint: &EndpointId,
        tenant: &TenantId,
        from: i64,
        to: i64,
        deliveries: &[NewDelivery],
    ) -> StoreResult<bool> {
        // One call (`sql/webhooks/fan_out.sql`): migration 12's
        // `wa_server_webhook_fan_out_v1` locks the row holding the stream's
        // cursor while it is `from` (the endpoint's own, an endpoint of its
        // tenant's own events, or the tenant's row of an endpoint of named
        // tenants), records the deliveries, in order, and moves the cursor.
        let ids: Vec<&str> = deliveries.iter().map(|d| d.id.as_str()).collect();
        let event_ids: Vec<Option<&str>> =
            deliveries.iter().map(|d| d.event_id.as_deref()).collect();
        let sequences: Vec<Option<i64>> = deliveries.iter().map(|d| d.sequence).collect();
        let types: Vec<&str> = deliveries.iter().map(|d| d.event_type.as_str()).collect();
        let created: Vec<OffsetDateTime> = deliveries.iter().map(|d| d.created_at).collect();
        let give_up: Vec<OffsetDateTime> = deliveries.iter().map(|d| d.give_up_at).collect();
        sqlx::query_scalar(sql::webhooks::FAN_OUT)
            .bind(endpoint.as_str())
            .bind(tenant.as_str())
            .bind(from)
            .bind(to)
            .bind(&ids)
            .bind(&event_ids)
            .bind(&sequences)
            .bind(&types)
            .bind(&created)
            .bind(&give_up)
            .fetch_one(&self.pool)
            .await
            .map_err(backend)
    }

    async fn insert_delivery(
        &self,
        tenant: &TenantId,
        endpoint: &EndpointId,
        delivery: &NewDelivery,
        reached_through: Option<&[TenantId]>,
    ) -> StoreResult<Option<Delivery>> {
        let mut tx = self.pool.begin().await.map_err(backend)?;
        if lock_if_reached(&mut tx, tenant, endpoint, reached_through)
            .await?
            .is_none()
        {
            return Ok(None);
        }
        // The tenant from the endpoint's own row: nothing for another's.
        let made = sqlx::query(sql::webhooks::INSERT_DELIVERY)
            .bind(delivery.id.as_str())
            .bind(endpoint.as_str())
            .bind(tenant.as_str())
            .bind(delivery.event_id.as_deref())
            .bind(delivery.sequence)
            .bind(&delivery.event_type)
            .bind(delivery.created_at)
            .bind(delivery.give_up_at)
            .fetch_optional(&mut *tx)
            .await
            .map_err(backend)?
            .as_ref()
            .map(delivery_row)
            .transpose()?;
        tx.commit().await.map_err(backend)?;
        Ok(made)
    }

    async fn claim(&self, request: &ClaimRequest) -> StoreResult<Vec<Claimed>> {
        let busy_endpoints: Vec<String> = request
            .busy_endpoints
            .iter()
            .map(|e| e.as_str().to_owned())
            .collect();
        let busy_tenants: Vec<String> = request
            .busy_tenants
            .iter()
            .map(|t| t.as_str().to_owned())
            .collect();
        let mut tx = self.pool.begin().await.map_err(backend)?;
        // `sql/webhooks/claim.sql`: each tenant's oldest due delivery,
        // locked `FOR UPDATE SKIP LOCKED`, leased and stamped with the
        // claim's token in one statement; then, in the same transaction,
        // their endpoints (`endpoints_by_ids.sql`) and named tenants.
        let rows = sqlx::query(sql::webhooks::CLAIM)
            .bind(request.now)
            .bind(after(request.now, request.lease))
            .bind(&busy_tenants)
            .bind(&busy_endpoints)
            .bind(i64::try_from(request.limit).unwrap_or(i64::MAX))
            .bind(&request.token.0)
            .fetch_all(&mut *tx)
            .await
            .map_err(backend)?;
        let deliveries = rows
            .iter()
            .map(delivery_row)
            .collect::<StoreResult<Vec<_>>>()?;
        let ids: Vec<String> = deliveries
            .iter()
            .map(|d| d.endpoint.as_str().to_owned())
            .collect();
        let endpoint_rows = sqlx::query(sql::webhooks::ENDPOINTS_BY_IDS)
            .bind(&ids)
            .fetch_all(&mut *tx)
            .await
            .map_err(backend)?;
        let endpoints = endpoints_of(&mut *tx, &endpoint_rows).await?;
        tx.commit().await.map_err(backend)?;
        Ok(deliveries
            .into_iter()
            .filter_map(|delivery| {
                let endpoint = endpoints
                    .iter()
                    .find(|e| e.id == delivery.endpoint)?
                    .clone();
                Some(Claimed {
                    delivery,
                    endpoint,
                    claim: request.token.clone(),
                })
            })
            .collect())
    }

    async fn settle(&self, attempt: &Attempt, now: OffsetDateTime) -> StoreResult<bool> {
        let (status, next) = match attempt.outcome {
            Outcome::Delivered => (DeliveryStatus::Delivered, None),
            Outcome::Retry(at) => (DeliveryStatus::Pending, Some(at)),
            Outcome::Failed => (DeliveryStatus::Failed, None),
        };
        // One call (`sql/webhooks/settle.sql`): migration 12's
        // `wa_server_webhook_settle_v1` settles the delivery while the
        // claim holds it, then, for an attempt that counts, its endpoint's
        // failure tracking (a delivery clears it; a failure starts it, and
        // disables an endpoint failing since before
        // `disable_if_failing_since`), in one transaction.
        sqlx::query_scalar(sql::webhooks::SETTLE)
            .bind(attempt.delivery.as_str())
            .bind(&attempt.claim.0)
            .bind(attempt.counted)
            .bind(attempt.started_at)
            .bind(i32::try_from(attempt.duration_ms).unwrap_or(i32::MAX))
            .bind(attempt.status.map(i32::from))
            .bind(attempt.error.as_ref().map(AttemptError::as_str))
            .bind(status.as_str())
            .bind(next)
            .bind(attempt.outcome == Outcome::Delivered)
            .bind(attempt.disable_if_failing_since)
            .bind(now)
            .fetch_one(&self.pool)
            .await
            .map_err(backend)
    }

    async fn deliveries(
        &self,
        tenant: &TenantId,
        endpoint: &EndpointId,
        page: &PageRequest,
    ) -> StoreResult<Option<Listing<Delivery>>> {
        if !self.owned(tenant, endpoint).await? {
            return Ok(None);
        }
        let rows = sqlx::query(sql::webhooks::DELIVERIES)
            .bind(endpoint.as_str())
            .bind(page.after.as_deref())
            .bind(i64::try_from(page.limit + 1).unwrap_or(i64::MAX))
            .fetch_all(&self.pool)
            .await
            .map_err(backend)?;
        let items = rows
            .iter()
            .map(delivery_row)
            .collect::<StoreResult<Vec<_>>>()?;
        Ok(Some(listing(items, page.limit, |d| {
            d.id.as_str().to_owned()
        })))
    }

    async fn retry_delivery(
        &self,
        tenant: &TenantId,
        endpoint: &EndpointId,
        id: &DeliveryId,
        now: OffsetDateTime,
        give_up_at: OffsetDateTime,
    ) -> StoreResult<Option<Delivery>> {
        if !self.owned(tenant, endpoint).await? {
            return Ok(None);
        }
        sqlx::query(sql::webhooks::RETRY_DELIVERY)
            .bind(id.as_str())
            .bind(endpoint.as_str())
            .bind(now)
            .bind(give_up_at)
            .execute(&self.pool)
            .await
            .map_err(backend)?;
        sqlx::query(sql::webhooks::DELIVERY)
            .bind(id.as_str())
            .bind(endpoint.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(backend)?
            .as_ref()
            .map(delivery_row)
            .transpose()
    }

    async fn purge_deliveries(&self, before: OffsetDateTime) -> StoreResult<u64> {
        let done = sqlx::query(sql::webhooks::PURGE_DELIVERIES)
            .bind(before)
            .execute(&self.pool)
            .await
            .map_err(backend)?;
        Ok(done.rows_affected())
    }

    async fn pending(&self, now: OffsetDateTime) -> StoreResult<PendingDeliveries> {
        // The partial index on pending rows answers it alone.
        let row = sqlx::query(sql::webhooks::PENDING)
            .bind(now)
            .fetch_one(&self.pool)
            .await
            .map_err(backend)?;
        let count: i64 = get(&row, "pending")?;
        let oldest_due: Option<OffsetDateTime> = get(&row, "oldest_due")?;
        Ok(PendingDeliveries {
            count: u64::try_from(count).unwrap_or(0),
            oldest_due,
        })
    }
}
