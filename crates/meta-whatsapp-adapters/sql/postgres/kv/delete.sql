-- `PostgresKvStore::delete`: make a live key a tombstone (one row affected
-- when it was live).
-- $1 namespace, $2 key.
--
-- The liveness predicate is `get.sql`'s, written out (see there); the
-- tombstone is `cas_delete.sql`'s.
UPDATE {prefix}kv SET value = NULL, expires_at = NULL, updated_at = now()
WHERE namespace = $1 AND key = $2
  AND value IS NOT NULL AND (expires_at IS NULL OR expires_at > now())
