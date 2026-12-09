-- A number's conversations, most recent first: the page before a cursor.
-- ?1 phone_number_id, ?2 limit, ?3 the cursor's last_message_at (unix µs),
-- ?4 the cursor's contact.
-- The column list is the one `summary_from_row` reads: identical in
-- conversations.sql and conversations_before.sql.
SELECT phone_number_id, contact, last_message_at, last_inbound_at, last_text_utf8, unread
FROM {prefix}conversations
WHERE phone_number_id = ?1 AND (last_message_at, contact) < (?3, ?4)
ORDER BY last_message_at DESC, contact DESC LIMIT ?2
