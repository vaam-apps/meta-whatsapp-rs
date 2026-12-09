//! Every statement the backend runs, one `.sql` file each under this
//! crate's `sql/<area>/<operation>.sql`, embedded at compile time
//! (`include_str!`): no SQL text in the Rust. Each file opens with a `--`
//! comment saying what it does and its parameters (`$1`, `$2`, ...). The
//! service's tables have no prefix, so the files are plain SQL, run as
//! they are. The functions some of them call (`wa_server_<area>_<op>_v1`)
//! are created by migration 12 (`migrations/0012_store_functions.sql`).

/// WABA and number bindings (`PgStore`).
pub(crate) mod bindings {
    /// `sql/bindings/all_wabas.sql`.
    pub(crate) const ALL_WABAS: &str = include_str!("../sql/bindings/all_wabas.sql");
    /// `sql/bindings/bind_number.sql`.
    pub(crate) const BIND_NUMBER: &str = include_str!("../sql/bindings/bind_number.sql");
    /// `sql/bindings/bind_waba_row.sql`.
    pub(crate) const BIND_WABA_ROW: &str = include_str!("../sql/bindings/bind_waba_row.sql");
    /// `sql/bindings/lock_tenant.sql`.
    pub(crate) const LOCK_TENANT: &str = include_str!("../sql/bindings/lock_tenant.sql");
    /// `sql/bindings/number.sql`.
    pub(crate) const NUMBER: &str = include_str!("../sql/bindings/number.sql");
    /// `sql/bindings/numbers.sql`.
    pub(crate) const NUMBERS: &str = include_str!("../sql/bindings/numbers.sql");
    /// `sql/bindings/read_number_tombstone.sql`.
    pub(crate) const READ_NUMBER_TOMBSTONE: &str =
        include_str!("../sql/bindings/read_number_tombstone.sql");
    /// `sql/bindings/read_waba_tombstone.sql`.
    pub(crate) const READ_WABA_TOMBSTONE: &str =
        include_str!("../sql/bindings/read_waba_tombstone.sql");
    /// `sql/bindings/release_unlisted_numbers.sql`.
    pub(crate) const RELEASE_UNLISTED_NUMBERS: &str =
        include_str!("../sql/bindings/release_unlisted_numbers.sql");
    /// `sql/bindings/set_credit_allocation_if.sql`.
    pub(crate) const SET_CREDIT_ALLOCATION_IF: &str =
        include_str!("../sql/bindings/set_credit_allocation_if.sql");
    /// `sql/bindings/set_waba_status.sql`.
    pub(crate) const SET_WABA_STATUS: &str = include_str!("../sql/bindings/set_waba_status.sql");
    /// `sql/bindings/set_waba_status_if.sql`.
    pub(crate) const SET_WABA_STATUS_IF: &str =
        include_str!("../sql/bindings/set_waba_status_if.sql");
    /// `sql/bindings/unbind_waba.sql`.
    pub(crate) const UNBIND_WABA: &str = include_str!("../sql/bindings/unbind_waba.sql");
    /// `sql/bindings/unbind_waba_if.sql`.
    pub(crate) const UNBIND_WABA_IF: &str = include_str!("../sql/bindings/unbind_waba_if.sql");
    /// `sql/bindings/waba.sql`.
    pub(crate) const WABA: &str = include_str!("../sql/bindings/waba.sql");
    /// `sql/bindings/waba_numbers.sql`.
    pub(crate) const WABA_NUMBERS: &str = include_str!("../sql/bindings/waba_numbers.sql");
    /// `sql/bindings/wabas.sql`.
    pub(crate) const WABAS: &str = include_str!("../sql/bindings/wabas.sql");
}

/// The event outbox (`PgEventStore`).
pub(crate) mod events {
    /// `sql/events/erase_contacts.sql`.
    pub(crate) const ERASE_CONTACTS: &str = include_str!("../sql/events/erase_contacts.sql");
    /// `sql/events/get.sql`.
    pub(crate) const GET: &str = include_str!("../sql/events/get.sql");
    /// `sql/events/headers_after.sql`.
    pub(crate) const HEADERS_AFTER: &str = include_str!("../sql/events/headers_after.sql");
    /// `sql/events/insert.sql`.
    pub(crate) const INSERT: &str = include_str!("../sql/events/insert.sql");
    /// `sql/events/page.sql`.
    pub(crate) const PAGE: &str = include_str!("../sql/events/page.sql");
    /// `sql/events/purge.sql`.
    pub(crate) const PURGE: &str = include_str!("../sql/events/purge.sql");
    /// `sql/events/received_media.sql`.
    pub(crate) const RECEIVED_MEDIA: &str = include_str!("../sql/events/received_media.sql");
}

/// The store's health check (`PgStore::ping`).
pub(crate) mod health {
    /// `sql/health/ping.sql`.
    pub(crate) const PING: &str = include_str!("../sql/health/ping.sql");
}

/// Idempotency records, a tenant's (`wa_server_idempotency`) and an operator's (`wa_server_admin_idempotency`): one file per table.
pub(crate) mod idempotency {
    /// `sql/idempotency/admin_claim.sql`.
    pub(crate) const ADMIN_CLAIM: &str = include_str!("../sql/idempotency/admin_claim.sql");
    /// `sql/idempotency/admin_complete.sql`.
    pub(crate) const ADMIN_COMPLETE: &str = include_str!("../sql/idempotency/admin_complete.sql");
    /// `sql/idempotency/admin_purge.sql`.
    pub(crate) const ADMIN_PURGE: &str = include_str!("../sql/idempotency/admin_purge.sql");
    /// `sql/idempotency/admin_release.sql`.
    pub(crate) const ADMIN_RELEASE: &str = include_str!("../sql/idempotency/admin_release.sql");
    /// `sql/idempotency/claim.sql`.
    pub(crate) const CLAIM: &str = include_str!("../sql/idempotency/claim.sql");
    /// `sql/idempotency/complete.sql`.
    pub(crate) const COMPLETE: &str = include_str!("../sql/idempotency/complete.sql");
    /// `sql/idempotency/purge.sql`.
    pub(crate) const PURGE: &str = include_str!("../sql/idempotency/purge.sql");
    /// `sql/idempotency/release.sql`.
    pub(crate) const RELEASE: &str = include_str!("../sql/idempotency/release.sql");
}

/// API keys (`PgStore`).
pub(crate) mod keys {
    /// `sql/keys/get.sql`.
    pub(crate) const GET: &str = include_str!("../sql/keys/get.sql");
    /// `sql/keys/insert.sql`.
    pub(crate) const INSERT: &str = include_str!("../sql/keys/insert.sql");
    /// `sql/keys/list.sql`.
    pub(crate) const LIST: &str = include_str!("../sql/keys/list.sql");
    /// `sql/keys/revoke.sql`.
    pub(crate) const REVOKE: &str = include_str!("../sql/keys/revoke.sql");
    /// `sql/keys/touch.sql`.
    pub(crate) const TOUCH: &str = include_str!("../sql/keys/touch.sql");
}

/// Leader turns (`PgLeaderLock`).
pub(crate) mod leader {
    /// `sql/leader/set_lease.sql`.
    pub(crate) const SET_LEASE: &str = include_str!("../sql/leader/set_lease.sql");
    /// `sql/leader/try_lock.sql`.
    pub(crate) const TRY_LOCK: &str = include_str!("../sql/leader/try_lock.sql");
}

/// The migration lock (`migrate`).
pub(crate) mod migrate {
    /// `sql/migrate/lock.sql`.
    pub(crate) const LOCK: &str = include_str!("../sql/migrate/lock.sql");
    /// `sql/migrate/unlock.sql`.
    pub(crate) const UNLOCK: &str = include_str!("../sql/migrate/unlock.sql");
}

/// Event notifications (`PgNotifier`).
pub(crate) mod notify {
    /// `sql/notify/notify.sql`.
    pub(crate) const NOTIFY: &str = include_str!("../sql/notify/notify.sql");
}

/// Signup attempts (`PgStore`).
pub(crate) mod signup {
    /// `sql/signup/attempt.sql`.
    pub(crate) const ATTEMPT: &str = include_str!("../sql/signup/attempt.sql");
    /// `sql/signup/attempts.sql`.
    pub(crate) const ATTEMPTS: &str = include_str!("../sql/signup/attempts.sql");
    /// `sql/signup/delete_attempt.sql`.
    pub(crate) const DELETE_ATTEMPT: &str = include_str!("../sql/signup/delete_attempt.sql");
    /// `sql/signup/save_attempt.sql`.
    pub(crate) const SAVE_ATTEMPT: &str = include_str!("../sql/signup/save_attempt.sql");
}

/// Tenants (`PgStore`).
pub(crate) mod tenants {
    /// `sql/tenants/clear_otp_settings.sql`.
    pub(crate) const CLEAR_OTP_SETTINGS: &str =
        include_str!("../sql/tenants/clear_otp_settings.sql");
    /// `sql/tenants/create.sql`.
    pub(crate) const CREATE: &str = include_str!("../sql/tenants/create.sql");
    /// `sql/tenants/delete.sql`.
    pub(crate) const DELETE: &str = include_str!("../sql/tenants/delete.sql");
    /// `sql/tenants/get.sql`.
    pub(crate) const GET: &str = include_str!("../sql/tenants/get.sql");
    /// `sql/tenants/list.sql`.
    pub(crate) const LIST: &str = include_str!("../sql/tenants/list.sql");
    /// `sql/tenants/otp_settings.sql`.
    pub(crate) const OTP_SETTINGS: &str = include_str!("../sql/tenants/otp_settings.sql");
    /// `sql/tenants/set_otp_settings.sql`.
    pub(crate) const SET_OTP_SETTINGS: &str = include_str!("../sql/tenants/set_otp_settings.sql");
    /// `sql/tenants/update.sql`.
    pub(crate) const UPDATE: &str = include_str!("../sql/tenants/update.sql");
}

/// The vault's entry records (`PgStore`).
pub(crate) mod vault {
    /// `sql/vault/entries.sql`.
    pub(crate) const ENTRIES: &str = include_str!("../sql/vault/entries.sql");
    /// `sql/vault/record.sql`.
    pub(crate) const RECORD: &str = include_str!("../sql/vault/record.sql");
}

/// Webhooks out (`PgWebhookStore`).
pub(crate) mod webhooks {
    /// `sql/webhooks/active_endpoints.sql`.
    pub(crate) const ACTIVE_ENDPOINTS: &str = include_str!("../sql/webhooks/active_endpoints.sql");
    /// `sql/webhooks/add_named_tenant.sql`.
    pub(crate) const ADD_NAMED_TENANT: &str = include_str!("../sql/webhooks/add_named_tenant.sql");
    /// `sql/webhooks/all_endpoints.sql`.
    pub(crate) const ALL_ENDPOINTS: &str = include_str!("../sql/webhooks/all_endpoints.sql");
    /// `sql/webhooks/claim.sql`.
    pub(crate) const CLAIM: &str = include_str!("../sql/webhooks/claim.sql");
    /// `sql/webhooks/create_endpoint.sql`.
    pub(crate) const CREATE_ENDPOINT: &str = include_str!("../sql/webhooks/create_endpoint.sql");
    /// `sql/webhooks/delete_endpoint.sql`.
    pub(crate) const DELETE_ENDPOINT: &str = include_str!("../sql/webhooks/delete_endpoint.sql");
    /// `sql/webhooks/deliveries.sql`.
    pub(crate) const DELIVERIES: &str = include_str!("../sql/webhooks/deliveries.sql");
    /// `sql/webhooks/delivery.sql`.
    pub(crate) const DELIVERY: &str = include_str!("../sql/webhooks/delivery.sql");
    /// `sql/webhooks/drop_named_tenants.sql`.
    pub(crate) const DROP_NAMED_TENANTS: &str =
        include_str!("../sql/webhooks/drop_named_tenants.sql");
    /// `sql/webhooks/drop_pending_deliveries.sql`.
    pub(crate) const DROP_PENDING_DELIVERIES: &str =
        include_str!("../sql/webhooks/drop_pending_deliveries.sql");
    /// `sql/webhooks/endpoint.sql`.
    pub(crate) const ENDPOINT: &str = include_str!("../sql/webhooks/endpoint.sql");
    /// `sql/webhooks/endpoint_tenants.sql`.
    pub(crate) const ENDPOINT_TENANTS: &str = include_str!("../sql/webhooks/endpoint_tenants.sql");
    /// `sql/webhooks/endpoints.sql`.
    pub(crate) const ENDPOINTS: &str = include_str!("../sql/webhooks/endpoints.sql");
    /// `sql/webhooks/endpoints_by_ids.sql`.
    pub(crate) const ENDPOINTS_BY_IDS: &str = include_str!("../sql/webhooks/endpoints_by_ids.sql");
    /// `sql/webhooks/fan_out.sql`.
    pub(crate) const FAN_OUT: &str = include_str!("../sql/webhooks/fan_out.sql");
    /// `sql/webhooks/insert_delivery.sql`.
    pub(crate) const INSERT_DELIVERY: &str = include_str!("../sql/webhooks/insert_delivery.sql");
    /// `sql/webhooks/lock_endpoint.sql`.
    pub(crate) const LOCK_ENDPOINT: &str = include_str!("../sql/webhooks/lock_endpoint.sql");
    /// `sql/webhooks/named_tenant_ids.sql`.
    pub(crate) const NAMED_TENANT_IDS: &str = include_str!("../sql/webhooks/named_tenant_ids.sql");
    /// `sql/webhooks/owned.sql`.
    pub(crate) const OWNED: &str = include_str!("../sql/webhooks/owned.sql");
    /// `sql/webhooks/pending.sql`.
    pub(crate) const PENDING: &str = include_str!("../sql/webhooks/pending.sql");
    /// `sql/webhooks/purge_deliveries.sql`.
    pub(crate) const PURGE_DELIVERIES: &str = include_str!("../sql/webhooks/purge_deliveries.sql");
    /// `sql/webhooks/reseal_secrets.sql`.
    pub(crate) const RESEAL_SECRETS: &str = include_str!("../sql/webhooks/reseal_secrets.sql");
    /// `sql/webhooks/retry_delivery.sql`.
    pub(crate) const RETRY_DELIVERY: &str = include_str!("../sql/webhooks/retry_delivery.sql");
    /// `sql/webhooks/rotate_secret.sql`.
    pub(crate) const ROTATE_SECRET: &str = include_str!("../sql/webhooks/rotate_secret.sql");
    /// `sql/webhooks/settle.sql`.
    pub(crate) const SETTLE: &str = include_str!("../sql/webhooks/settle.sql");
    /// `sql/webhooks/update_endpoint.sql`.
    pub(crate) const UPDATE_ENDPOINT: &str = include_str!("../sql/webhooks/update_endpoint.sql");
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// The `.sql` files of `dir`, recursively, as `sql/<area>/<op>.sql`.
    fn sql_files(dir: &Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sql_files(&path, found);
            } else if path.extension().is_some_and(|e| e == "sql") {
                let root = Path::new(env!("CARGO_MANIFEST_DIR"));
                found.push(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }

    /// Every file under `sql/` is embedded here (none is left behind,
    /// unused), opens with its `--` header, and holds one statement: no
    /// `;` outside its comments.
    #[test]
    fn every_sql_file_is_embedded_and_is_one_statement() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        sql_files(&root.join("sql"), &mut files);
        assert!(!files.is_empty());
        let this = include_str!("sql.rs");
        for file in files {
            assert!(
                this.contains(&format!("include_str!(\"../{file}\")")),
                "{file} is not embedded"
            );
            let text = std::fs::read_to_string(root.join(&file)).unwrap();
            assert!(text.starts_with("-- "), "{file} has no header comment");
            let statement: String = text
                .lines()
                .filter(|l| !l.trim_start().starts_with("--"))
                .collect::<Vec<_>>()
                .join("\n");
            assert!(!statement.trim().is_empty(), "{file} has no statement");
            assert!(
                !statement.contains(';'),
                "{file} holds more than one statement"
            );
        }
    }
}
