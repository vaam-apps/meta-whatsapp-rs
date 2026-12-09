-- Record that one identity became another; a link already recorded changes
-- nothing, and no row is affected.
-- ?1 phone_number_id, ?2 previous, ?3 current, ?4 ts (unix µs).
INSERT INTO {prefix}identity_links (phone_number_id, previous, current, ts)
VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING
