-- Erase the messages of a conversation keyed by an erased person.
-- ?1 phone_number_id, ?2 contact.
DELETE FROM {prefix}messages WHERE phone_number_id = ?1 AND contact = ?2
