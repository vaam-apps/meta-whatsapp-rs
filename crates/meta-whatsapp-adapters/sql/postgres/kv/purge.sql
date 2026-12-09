-- `PostgresKvStore::purge_expired`: delete the rows that have been dead
-- (tombstones and expired rows) and untouched for more than ten minutes.
-- No parameters.
--
-- The grace only has to outlast one in-flight statement (the window between
-- drawing a version and inserting); ten minutes is orders of magnitude more
-- than that. A younger dead row stops a write already in flight when its key
-- died from re-creating the key with a lower version than the dead one.
DELETE FROM {prefix}kv
WHERE (value IS NULL OR expires_at <= now())
  AND updated_at < now() - interval '10 minutes'
