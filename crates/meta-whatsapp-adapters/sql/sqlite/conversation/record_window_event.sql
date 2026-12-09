-- Record a window event; one already recorded (same number and id) changes
-- nothing, and no row is affected.
-- ?1 phone_number_id, ?2 id, ?3 contact, ?4 kind, ?5 ts (unix µs).
INSERT INTO {prefix}window_events (phone_number_id, id, contact, kind, ts)
VALUES (?1, ?2, ?3, ?4, ?5)
ON CONFLICT DO NOTHING
