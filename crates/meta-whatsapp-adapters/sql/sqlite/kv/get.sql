-- The live record of a key: its value, version and deadline.
-- ?1 namespace (bytes), ?2 key (bytes), ?3 now (unix microseconds).
-- A record is live when it has not expired at `now` (`?3`): the predicate
-- `(expires_at IS NULL OR expires_at > ?3)` must stay identical in
-- kv/get.sql, kv/live.sql and kv/delete.sql.
SELECT value, version, expires_at FROM {prefix}kv
WHERE namespace = ?1 AND key = ?2 AND (expires_at IS NULL OR expires_at > ?3)
