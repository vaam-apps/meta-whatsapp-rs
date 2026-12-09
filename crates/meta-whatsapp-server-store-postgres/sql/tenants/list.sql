-- A page of tenants in id order (byte order: the column is COLLATE "C").
-- $1 the cursor, the last id of the page before (NULL for the first page),
-- $2 the limit (one more than the page, to know whether more follow).
SELECT id, name, status, created_at, updated_at FROM wa_server_tenants
WHERE $1::text IS NULL OR id > $1 ORDER BY id LIMIT $2
