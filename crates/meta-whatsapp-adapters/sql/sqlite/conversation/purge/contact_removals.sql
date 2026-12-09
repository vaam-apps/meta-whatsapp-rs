-- Purge the kept contact removals older than the cutoff.
-- ?1 the cutoff (unix µs), ?2 the business number, or NULL for every number.
-- The scope `(?2 IS NULL OR phone_number_id = ?2)` must stay identical in
-- the five purge/*.sql files.
DELETE FROM {prefix}synced_contacts
WHERE removed = 1 AND synced_at < ?1 AND (?2 IS NULL OR phone_number_id = ?2)
