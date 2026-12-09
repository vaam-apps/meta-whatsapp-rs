-- Remove a key's record (compare_and_swap to nothing).
-- ?1 namespace (bytes), ?2 key (bytes).
DELETE FROM {prefix}kv WHERE namespace = ?1 AND key = ?2
