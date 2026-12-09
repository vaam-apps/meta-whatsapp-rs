-- `PostgresKvStore::compare_and_swap` to a value: overwrite a live key whose
-- version is `$3`; returns the new version, or no row when it is not.
-- $1 namespace, $2 key, $3 expected version, $4 value, $5 TTL in
-- microseconds (BIGINT) or NULL, $6 deadline (TIMESTAMPTZ) or NULL, $7 keep
-- the stored expiry (`Expiry::Keep`).
--
-- Under READ COMMITTED a concurrent writer's update makes Postgres re-check
-- the `WHERE` against the committed row, so of N racers on one version
-- exactly one matches. The expiry expression is `put.sql`'s and the
-- liveness predicate `get.sql`'s, written out (see there).
UPDATE {prefix}kv SET
  value = $4,
  version = nextval('{prefix}kv_version_seq'),
  expires_at = CASE WHEN $7 THEN expires_at ELSE
    COALESCE($6::timestamptz,
      CASE WHEN now() + $5::bigint * interval '1 microsecond'
                > timestamptz '9999-12-31 23:59:59.999999+00'
        THEN NULL
        ELSE now() + $5::bigint * interval '1 microsecond' END)
  END,
  updated_at = now()
WHERE namespace = $1 AND key = $2 AND version = $3
  AND value IS NOT NULL AND (expires_at IS NULL OR expires_at > now())
RETURNING version
