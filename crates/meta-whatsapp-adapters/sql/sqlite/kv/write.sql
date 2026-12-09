-- Write a record, replacing any stored under its key.
-- ?1 namespace (bytes), ?2 key (bytes), ?3 value (bytes), ?4 version,
-- ?5 expires_at (unix microseconds, NULL: never).
INSERT INTO {prefix}kv (namespace, key, value, version, expires_at)
VALUES (?1, ?2, ?3, ?4, ?5)
ON CONFLICT (namespace, key) DO UPDATE SET
  value = excluded.value, version = excluded.version,
  expires_at = excluded.expires_at
