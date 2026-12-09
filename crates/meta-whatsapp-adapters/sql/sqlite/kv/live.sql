-- The live record's version and deadline, read under the write lock.
-- ?1 namespace (bytes), ?2 key (bytes), ?3 now (unix microseconds).
-- The liveness predicate must stay identical in kv/get.sql, kv/live.sql
-- and kv/delete.sql.
SELECT version, expires_at FROM {prefix}kv
WHERE namespace = ?1 AND key = ?2 AND (expires_at IS NULL OR expires_at > ?3)
