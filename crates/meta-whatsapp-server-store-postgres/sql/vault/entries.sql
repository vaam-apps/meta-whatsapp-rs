-- A page of the vault's entries in key order. The cursor is a key,
-- `<kind>/<id>`: its kind and id, compared as a pair (byte order of the
-- key, as '/' sorts before every digit).
-- $1 the cursor's kind (NULL for the first page), $2 its id, $3 the limit
-- (one more than the page).
SELECT kind, id FROM wa_server_vault_records
WHERE $1::text IS NULL OR (kind, id) > ($1, $2)
ORDER BY kind, id LIMIT $3
