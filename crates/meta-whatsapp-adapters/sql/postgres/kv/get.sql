-- `PostgresKvStore::get`: the live record of a key.
-- $1 namespace, $2 key.
--
-- A row is live when it is not a tombstone and has not expired by the
-- server's clock. The liveness predicate is written out in `get.sql`,
-- `cas_set.sql`, `cas_delete.sql`, `delete.sql` and `put.sql` (its
-- conflict arm): keep them identical.
SELECT value, version, expires_at FROM {prefix}kv
WHERE namespace = $1 AND key = $2
  AND value IS NOT NULL AND (expires_at IS NULL OR expires_at > now())
