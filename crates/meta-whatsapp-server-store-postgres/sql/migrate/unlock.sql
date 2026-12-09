-- Release the migration lock taken by `lock.sql` on the same connection.
-- $1 the lock's key.
SELECT pg_advisory_unlock($1)
