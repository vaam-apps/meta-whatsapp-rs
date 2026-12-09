-- Delete a conversation's summary: an erasure of the person it is keyed by,
-- or no message left after a deletion.
-- ?1 phone_number_id, ?2 contact.
DELETE FROM {prefix}conversations WHERE phone_number_id = ?1 AND contact = ?2
