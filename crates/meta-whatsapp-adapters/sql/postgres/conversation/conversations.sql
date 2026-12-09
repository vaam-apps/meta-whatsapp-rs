-- `PostgresConversationStore::conversations`, the first page: a business
-- number's inbox, latest first by `(last_message_at, contact)`.
-- $1 business number, $2 limit.
--
-- The column list is written out in `conversations.sql` and
-- `conversations_before.sql`: keep them identical (`summary_from_row`
-- reads them).
SELECT phone_number_id, contact, last_message_at, last_inbound_at, last_text_utf8, unread
FROM {prefix}conversations
WHERE phone_number_id = $1
ORDER BY last_message_at DESC, contact DESC LIMIT $2
