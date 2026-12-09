-- Set the status of every number of a WABA.
-- $1 the WABA, $2 the status.
UPDATE wa_server_numbers SET status = $2, updated_at = now() WHERE waba_id = $1
