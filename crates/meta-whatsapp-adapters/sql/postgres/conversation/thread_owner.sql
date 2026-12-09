-- `PostgresConversationStore::thread_owner`: a conversation's thread ownership.
-- $1 business number, $2 contact.
SELECT owner, role, app_id, since FROM {prefix}thread_owners
WHERE phone_number_id = $1 AND contact = $2
