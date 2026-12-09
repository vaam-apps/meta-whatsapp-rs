-- `PostgresKvStore::put_if_absent`: insert a key unless it is live; returns
-- the new version, or no row when the key is live.
-- $1 namespace, $2 key, $3 value, $4 TTL in microseconds (BIGINT) or NULL,
-- $5 deadline (TIMESTAMPTZ) or NULL (`Keep` on a new record: both NULL,
-- "never").
--
-- The expiry expression is `put.sql`'s, written out (see there). The
-- conflict arm locks the existing row and only overwrites a tombstone or an
-- expired row.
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
  expires_at = EXCLUDED.expires_at,
  updated_at = now()
WHERE kv.value IS NULL OR (kv.expires_at IS NOT NULL AND kv.expires_at <= now())
RETURNING version
