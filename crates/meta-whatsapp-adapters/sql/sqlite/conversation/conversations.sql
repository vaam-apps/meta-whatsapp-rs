-- A number's conversations, most recent first: the first page.
-- ?1 phone_number_id, ?2 limit.
-- The column list is the one `summary_from_row` reads: identical in
-- conversations.sql and conversations_before.sql.
SELECT phone_number_id, contact, last_message_at, last_inbound_at, last_text_utf8, unread
FROM {prefix}conversations
WHERE phone_number_id = ?1
ORDER BY last_message_at DESC, contact DESC LIMIT ?2
