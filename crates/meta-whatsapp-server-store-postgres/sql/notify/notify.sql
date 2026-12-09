-- Wake every replica's streams of a tenant: a notification on the
-- deployment's channel, sent after the outbox insert committed. A wake-up
-- only, `<sequence> <tenant>`, nothing of the event.
-- $1 the channel, $2 the payload.
SELECT pg_notify($1, $2)
