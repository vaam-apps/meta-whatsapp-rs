-- `PostgresConversationStore::erase_all`, its second statement: the number
-- lock, exclusive.
-- $1 business number.
--
-- A stable identifier (the messages table's object id, then `hashtext` of the
-- business number): every replica, of every release, must take the same
-- lock. Appends take it shared (`append.sql`, `append_synced.sql`), so the
-- deletion's snapshot holds every append that took it before, and no append
-- of the number can start meanwhile.
SELECT pg_advisory_xact_lock('{prefix}messages'::regclass::oid::int4, hashtext($1))
