-- Draw the next version from the store's one counter row, under the write
-- lock: versions strictly increase and are never reused. No parameters.
UPDATE {prefix}kv_version SET version = version + 1 WHERE id = 1 RETURNING version
