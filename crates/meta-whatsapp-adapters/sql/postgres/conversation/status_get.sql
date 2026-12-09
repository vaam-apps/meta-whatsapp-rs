-- `PostgresConversationStore::update_status` and `revoke`, the read of the
-- status compare-and-swap: a message's stored status.
-- $1 id, $2 business number, $3 the direction a revoke is restricted to,
-- NULL for a status update.
--
-- Rust decides with `DeliveryStatus::supersedes` (the rule lives in
-- `meta-whatsapp-core`, not re-encoded in SQL), then swaps with
-- `status_swap.sql`. Both match `id` and `phone_number_id`, so an event of
-- one business number never changes a row of another.
SELECT status FROM {prefix}messages
WHERE id = $1 AND phone_number_id = $2 AND ($3::text IS NULL OR direction = $3)
