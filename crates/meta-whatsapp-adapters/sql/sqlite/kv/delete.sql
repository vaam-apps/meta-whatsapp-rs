-- Remove a key's record and say whether the record removed was live: one
-- statement, atomic on its own.
-- ?1 namespace (bytes), ?2 key (bytes), ?3 now (unix microseconds).
-- The liveness predicate must stay identical in kv/get.sql, kv/live.sql
-- and kv/delete.sql.
DELETE FROM {prefix}kv WHERE namespace = ?1 AND key = ?2
RETURNING (expires_at IS NULL OR expires_at > ?3)
