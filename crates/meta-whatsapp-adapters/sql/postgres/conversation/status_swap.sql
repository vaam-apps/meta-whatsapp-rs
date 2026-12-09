-- `PostgresConversationStore::update_status` and `revoke`, the swap of the
-- status compare-and-swap: one row affected when the status is still the
-- one `status_get.sql` read; none when a concurrent update moved it (Rust
-- then reads it again).
-- $1 id, $2 business number, $3 the status read, $4 the new status, $5 its
-- time, $6 the error (JSON text) or NULL to keep the stored one, $7 the
-- direction a revoke is restricted to, NULL for a status update.
UPDATE {prefix}messages SET status = $4, status_at = $5,
  error_json = COALESCE($6::json, error_json)
WHERE id = $1 AND phone_number_id = $2 AND status = $3
  AND ($7::text IS NULL OR direction = $7)
