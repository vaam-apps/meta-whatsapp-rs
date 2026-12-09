-- The links naming an identity on either side, oldest first.
-- ?1 phone_number_id, ?2 the identity.
SELECT phone_number_id, previous, current, ts FROM {prefix}identity_links
WHERE phone_number_id = ?1 AND (previous = ?2 OR current = ?2)
ORDER BY ts, previous, current
