-- Delete the records expired at `now` (a record is gone at its deadline
-- exactly).
-- ?1 now (unix microseconds).
DELETE FROM {prefix}kv WHERE expires_at IS NOT NULL AND expires_at <= ?1
