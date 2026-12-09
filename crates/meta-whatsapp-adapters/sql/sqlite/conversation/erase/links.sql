-- Erase the identity links naming an erased person on either side.
-- ?1 phone_number_id, ?2 the person's id (never empty).
DELETE FROM {prefix}identity_links WHERE phone_number_id = ?1 AND (previous = ?2 OR current = ?2)
