-- `PostgresConversationStore::last_inbound_at`: when the contact last wrote.
-- $1 business number, $2 contact.
SELECT last_inbound_at FROM {prefix}conversations
WHERE phone_number_id = $1 AND contact = $2
