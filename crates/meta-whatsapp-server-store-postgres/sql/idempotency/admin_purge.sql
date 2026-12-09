-- Delete the operators' expired idempotency records. No lock of its own
-- (housekeeping holds its turn): two at once delete a record once.
DELETE FROM wa_server_admin_idempotency WHERE expires_at <= now()
