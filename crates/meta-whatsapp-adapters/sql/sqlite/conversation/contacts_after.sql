-- A number's synced contacts by contact: the page after a cursor.
-- ?1 phone_number_id, ?2 limit, ?3 the cursor's contact.
-- The column list is the one `contact_from_row` reads: identical in
-- put_contact.sql, contact.sql, contacts.sql and contacts_after.sql.
SELECT phone_number_id, contact, full_name_utf8, first_name_utf8,
  phone_number, user_id, parent_user_id, username_utf8, synced_at
FROM {prefix}synced_contacts
WHERE phone_number_id = ?1 AND contact > ?3 AND removed = 0
ORDER BY contact LIMIT ?2
