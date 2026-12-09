-- `PostgresConversationStore::erase_all`, under its locks: the inbound rows
-- of a business number that have no sender, with their payload, which Rust
-- reads the sender of (`StoredMessage::sender`).
-- $1 business number.
--
-- Rows written by an instance of the previous revision, or whose payload
-- migration 4 could not read (it holds U+0000, which the `json` operators
-- fail on), tombstones and redacted rows aside. The predicate after
-- `phone_number_id = $1 AND` is migration 4's `messages_unsent_idx`, word for
-- word, so the planner uses that index; it is written out in `unsent.sql`
-- and `fill_senders.sql` (`revoked` and `erased` are `StoredMessage::REVOKED`
-- and `StoredMessage::ERASED`). A test checks all three agree.
SELECT id, payload_json FROM {prefix}messages
WHERE phone_number_id = $1 AND sender IS NULL AND direction = 'inbound'
     AND kind_utf8 <> 'revoked'::bytea AND kind_utf8 <> 'erased'::bytea
