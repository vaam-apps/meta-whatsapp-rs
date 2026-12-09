-- Move a message to a new status; an error, when given, replaces the
-- stored one.
-- ?1 phone_number_id, ?2 id, ?3 status, ?4 status_at (unix µs),
-- ?5 error (JSON text, NULL: keep the stored one).
UPDATE {prefix}messages SET status = ?3, status_at = ?4,
  error_json = COALESCE(?5, error_json)
WHERE phone_number_id = ?1 AND id = ?2
