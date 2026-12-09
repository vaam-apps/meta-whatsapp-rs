-- Record that the vault holds an entry (idempotent).
-- $1 kind, $2 id.
INSERT INTO wa_server_vault_records (kind, id) VALUES ($1, $2)
ON CONFLICT (kind, id) DO NOTHING
