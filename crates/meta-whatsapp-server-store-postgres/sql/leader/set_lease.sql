-- The turn's lease: once its transaction has sat idle this long, the
-- server ends its session, which releases the lock. For this transaction
-- only (`set_config`'s third argument).
-- $1 the lease, `<n>ms` (at least 1: 0 turns the timeout off).
SELECT set_config('idle_in_transaction_session_timeout', $1, true)
