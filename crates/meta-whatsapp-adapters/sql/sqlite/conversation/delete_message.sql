-- Delete one message.
-- ?1 phone_number_id, ?2 id.
DELETE FROM {prefix}messages WHERE phone_number_id = ?1 AND id = ?2
