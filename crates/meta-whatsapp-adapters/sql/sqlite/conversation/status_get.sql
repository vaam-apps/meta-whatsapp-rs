-- A message's stored status and direction, read under the write lock
-- before `DeliveryStatus::supersedes` decides (in Rust).
-- ?1 phone_number_id, ?2 id.
SELECT status, direction FROM {prefix}messages WHERE phone_number_id = ?1 AND id = ?2
