-- A synced contact's time and whether it is a kept removal, read under the
-- write lock before a removal.
-- ?1 phone_number_id, ?2 contact.
SELECT synced_at, removed FROM {prefix}synced_contacts
WHERE phone_number_id = ?1 AND contact = ?2
