-- Take a leader turn: the transaction-scoped advisory lock of the turn's
-- name, without waiting; held until the turn's transaction ends.
-- $1 the lock's key (`lock_key` of the name).
SELECT pg_try_advisory_xact_lock($1)
