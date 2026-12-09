-- Erase the synced contact (or kept removal) keyed by an erased person.
-- ?1 phone_number_id, ?2 contact.
DELETE FROM {prefix}synced_contacts WHERE phone_number_id = ?1 AND contact = ?2
