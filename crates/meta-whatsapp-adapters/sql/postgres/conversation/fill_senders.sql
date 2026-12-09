-- `PostgresConversationStore::erase_all`, under its locks: write the senders
-- Rust read from `unsent.sql`'s payloads.
-- $1 business number, $2 the rows' ids, $3 their senders (text[], the same
-- index in both).
--
-- The predicate is `unsent.sql`'s (migration 4's `messages_unsent_idx`),
-- written out (see there).
UPDATE {prefix}messages AS m SET sender = t.found
FROM UNNEST($2::text[], $3::text[]) AS t(row_id, found)
WHERE m.phone_number_id = $1 AND m.id = t.row_id AND sender IS NULL AND direction = 'inbound'
     AND kind_utf8 <> 'revoked'::bytea AND kind_utf8 <> 'erased'::bytea
