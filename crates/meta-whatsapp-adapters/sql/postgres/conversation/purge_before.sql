-- `PostgresConversationStore::purge_before`: one call of migration 5's
-- `{prefix}conversation_purge_v1`, which takes the purge lock and purges in
-- one round trip (see the migration). Returns the counts: messages,
-- conversations, window events, thread owners, contact removals.
-- $1 the cutoff, $2 the business number, or NULL for every number.
SELECT messages, conversations, window_events, thread_owners, contact_removals
FROM {prefix}conversation_purge_v1($1, $2)
