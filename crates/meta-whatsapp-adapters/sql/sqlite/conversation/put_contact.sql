-- Store a synced contact. A removal counts as stored: an older `add` is
-- refused (no row is affected).
-- ?1 phone_number_id, ?2 contact, ?3 full name (bytes), ?4 first name
-- (bytes), ?5 phone number, ?6 user_id, ?7 parent_user_id, ?8 username
-- (bytes), ?9 synced_at (unix µs).
-- The column list is the one `contact_from_row` reads: identical in
-- put_contact.sql, contact.sql, contacts.sql and contacts_after.sql.
INSERT INTO {prefix}synced_contacts (phone_number_id, contact, full_name_utf8, first_name_utf8,
  phone_number, user_id, parent_user_id, username_utf8, synced_at, removed)
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0)
ON CONFLICT (phone_number_id, contact) DO UPDATE SET
  full_name_utf8 = excluded.full_name_utf8,
  first_name_utf8 = excluded.first_name_utf8,
  phone_number = excluded.phone_number, user_id = excluded.user_id,
  parent_user_id = excluded.parent_user_id,
  username_utf8 = excluded.username_utf8, synced_at = excluded.synced_at,
  removed = 0
WHERE excluded.synced_at >= synced_at
