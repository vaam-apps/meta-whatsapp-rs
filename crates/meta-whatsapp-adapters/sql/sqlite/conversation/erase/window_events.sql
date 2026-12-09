-- Erase the window events of a conversation keyed by an erased person.
-- ?1 phone_number_id, ?2 contact.
DELETE FROM {prefix}window_events WHERE phone_number_id = ?1 AND contact = ?2
