-- Record an API key's use, at most once a minute.
-- $1 key id.
UPDATE wa_server_api_keys SET last_used_at = now() WHERE key_id = $1
AND (last_used_at IS NULL OR last_used_at < now() - interval '1 minute')
