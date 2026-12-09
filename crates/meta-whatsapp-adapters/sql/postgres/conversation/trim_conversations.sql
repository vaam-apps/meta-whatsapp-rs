-- `PostgresConversationStore::trim_conversations`: one call of migration 5's
-- `{prefix}conversation_trim_v1`, which takes the purge lock and trims in one
-- round trip (see the migration). Returns the counts: messages,
-- conversations.
-- $1 the rows each conversation keeps, $2 the business number, or NULL for
-- every number.
SELECT messages, conversations FROM {prefix}conversation_trim_v1($1, $2)
