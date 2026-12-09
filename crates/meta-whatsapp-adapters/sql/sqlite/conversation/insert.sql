-- Insert a message's row. A conflict on the key `(phone_number_id, id)` or
-- on the id alone (today's rule, the unique index on `id`): nothing is
-- written, and no row is affected.
-- ?1 id, ?2 phone_number_id, ?3 contact, ?4 direction, ?5 kind (bytes),
-- ?6 text (bytes), ?7 payload (JSON text), ?8 status, ?9 ts (unix µs),
-- ?10 status_at (unix µs), ?11 error (JSON text), ?12 sender.
INSERT INTO {prefix}messages (id, phone_number_id, contact, direction, kind_utf8,
  text_utf8, payload_json, status, ts, status_at, error_json, sender)
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
ON CONFLICT DO NOTHING
