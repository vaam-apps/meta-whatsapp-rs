-- `PostgresConversationStore::contacts`, the first page: a business number's
-- synced contacts (not the removals), by contact.
-- $1 business number, $2 limit.
--
-- The column list is `put_contact.sql`'s, written out (see there).
SELECT phone_number_id, contact, full_name_utf8, first_name_utf8,
  phone_number, user_id, parent_user_id, username_utf8, synced_at
FROM {prefix}synced_contacts
WHERE phone_number_id = $1 AND NOT removed ORDER BY contact LIMIT $2
