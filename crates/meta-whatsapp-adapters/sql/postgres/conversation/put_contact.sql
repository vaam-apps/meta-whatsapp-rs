-- `PostgresConversationStore::put_contact`: store a synced contact unless the
-- stored row (a contact or a removal) is later; one row when stored.
-- $1 business number, $2 contact, $3 full name, $4 first name (UTF-8 bytes
-- or NULL), $5 phone number or NULL, $6 user id (BSUID) or NULL, $7 parent
-- user id or NULL, $8 username (UTF-8 bytes) or NULL, $9 synced at.
--
-- The column list is written out in `put_contact.sql`, `contact.sql`,
-- `contacts.sql` and `contacts_after.sql`: keep them identical
-- (`contact_from_row` reads them).
INSERT INTO {prefix}synced_contacts AS p (phone_number_id, contact, full_name_utf8,
  first_name_utf8, phone_number, user_id, parent_user_id, username_utf8, synced_at)
VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
ON CONFLICT (phone_number_id, contact) DO UPDATE SET
  full_name_utf8 = EXCLUDED.full_name_utf8,
  first_name_utf8 = EXCLUDED.first_name_utf8,
  phone_number = EXCLUDED.phone_number, user_id = EXCLUDED.user_id,
  parent_user_id = EXCLUDED.parent_user_id,
  username_utf8 = EXCLUDED.username_utf8, synced_at = EXCLUDED.synced_at,
  removed = false
WHERE EXCLUDED.synced_at >= p.synced_at
RETURNING 1 AS stored
