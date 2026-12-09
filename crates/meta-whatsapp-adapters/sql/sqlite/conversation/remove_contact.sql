-- Keep a contact's removal: the removal's key and time, nothing of the
-- contact.
-- ?1 phone_number_id, ?2 contact, ?3 synced_at (unix µs).
INSERT INTO {prefix}synced_contacts (phone_number_id, contact, synced_at, removed)
VALUES (?1, ?2, ?3, 1)
ON CONFLICT (phone_number_id, contact) DO UPDATE SET
  full_name_utf8 = NULL, first_name_utf8 = NULL, phone_number = NULL,
  user_id = NULL, parent_user_id = NULL, username_utf8 = NULL,
  synced_at = excluded.synced_at, removed = 1
