-- `PostgresConversationStore::erase_all`, its first statement: the purge
-- lock, shared. No parameters.
--
-- A stable identifier (the conversations table's object id, then 0): every
-- replica, of every release, must take the same lock. Purges and trims take
-- it exclusive (migration 5's functions), so an erasure waits for one in
-- progress and never deadlocks with it. Its own statement, as the number
-- lock (`erase_lock_number.sql`) is, so the deletion's snapshot is taken
-- after both are held.
SELECT pg_advisory_xact_lock_shared('{prefix}conversations'::regclass::oid::int4, 0)
