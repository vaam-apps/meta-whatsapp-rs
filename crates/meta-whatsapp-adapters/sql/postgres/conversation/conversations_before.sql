-- `PostgresConversationStore::conversations`, a later page: the summaries
-- before the cursor `($3, $4)`, latest first by `(last_message_at, contact)`.
-- $1 business number, $2 limit, $3 the cursor's time, $4 its contact.
--
-- The column list is `conversations.sql`'s, written out (see there).
SELECT phone_number_id, contact, last_message_at, last_inbound_at, last_text_utf8, unread
FROM {prefix}conversations
WHERE phone_number_id = $1 AND (last_message_at, contact) < ($3, $4)
ORDER BY last_message_at DESC, contact DESC LIMIT $2
