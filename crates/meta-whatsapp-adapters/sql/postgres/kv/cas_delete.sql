-- `PostgresKvStore::compare_and_swap` to nothing: make a live key whose
-- version is `$3` a tombstone (one row affected when it was).
-- $1 namespace, $2 key, $3 expected version.
--
-- The tombstone stays until `purge.sql`, so a writer that drew a version
-- before the delete still meets a row, takes the conflict arm and re-draws.
-- The liveness predicate is `get.sql`'s, written out (see there).
UPDATE {prefix}kv SET value = NULL, expires_at = NULL, updated_at = now()
WHERE namespace = $1 AND key = $2 AND version = $3
  AND value IS NOT NULL AND (expires_at IS NULL OR expires_at > now())
