-- `PostgresConversationStore::contacts`, a later page: the synced contacts
-- after the cursor `$3`, by contact.
-- $1 business number, $2 limit, $3 the cursor's contact.
--
-- The column list is `put_contact.sql`'s, written out (see there).
SELECT phone_number_id, contact, full_name_utf8, first_name_utf8,
  phone_number, user_id, parent_user_id, username_utf8, synced_at
FROM {prefix}synced_contacts
WHERE phone_number_id = $1 AND contact > $3 AND NOT removed
ORDER BY contact LIMIT $2
