-- Take the service's migration lock (`MIGRATION_LOCK`), a session lock
-- held on its own connection while the library's migrations and the
-- service's run, so two replicas starting at once never interleave them.
-- $1 the lock's key.
SELECT pg_advisory_lock($1)
