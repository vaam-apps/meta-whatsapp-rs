-- `PostgresKvStore::put`: insert or overwrite a key; returns its new version.
-- $1 namespace, $2 key, $3 value, $4 TTL in microseconds (BIGINT) or NULL,
-- $5 deadline (TIMESTAMPTZ) or NULL, $6 keep the stored expiry (`Expiry::Keep`).
--
-- The new expiry: `$5`, else `now()` plus `$4`, else "never" (both NULL). A
-- TTL that lands after year 9999 by the server's clock (the last instant
-- `OffsetDateTime` represents at Postgres' precision) is "never" too, as in
-- `MemoryKvStore`: `OffsetDateTime` could not read it back, so storing it
-- would make the key unreadable. The expression is written out in
-- `put.sql`, `put_if_absent.sql` and `cas_set.sql`: keep them identical.
--
-- The version is drawn from the table-wide sequence; inside the conflict
-- arm it is drawn after the row lock, so successive versions of a key
-- strictly increase. `Keep` keeps the expiry of a live row, and means
-- "never" for a tombstone or an expired row.
INSERT INTO {prefix}kv AS kv (namespace, key, value, version, expires_at, updated_at)
VALUES (
  $1, $2, $3, nextval('{prefix}kv_version_seq'),
  COALESCE($5::timestamptz,
    CASE WHEN now() + $4::bigint * interval '1 microsecond'
              > timestamptz '9999-12-31 23:59:59.999999+00'
      THEN NULL
      ELSE now() + $4::bigint * interval '1 microsecond' END),
  now()
)
ON CONFLICT (namespace, key) DO UPDATE SET
  value = EXCLUDED.value,
  version = nextval('{prefix}kv_version_seq'),
  expires_at = CASE
    WHEN NOT $6 THEN EXCLUDED.expires_at
    WHEN kv.value IS NOT NULL AND (kv.expires_at IS NULL OR kv.expires_at > now())
      THEN kv.expires_at
    ELSE NULL END,
  updated_at = now()
RETURNING version
