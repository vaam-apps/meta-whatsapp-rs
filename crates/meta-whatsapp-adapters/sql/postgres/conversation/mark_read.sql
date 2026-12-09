-- `PostgresConversationStore::mark_read`: reset a conversation's unread count.
-- $1 business number, $2 contact.
UPDATE {prefix}conversations SET unread = 0 WHERE phone_number_id = $1 AND contact = $2
