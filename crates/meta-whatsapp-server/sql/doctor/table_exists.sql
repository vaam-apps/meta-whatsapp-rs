-- Whether a migration history table exists, resolved by the connection's
-- `search_path` as the migrations resolve it. A `SELECT` only.
-- $1 the table's name.
SELECT to_regclass($1) IS NOT NULL
