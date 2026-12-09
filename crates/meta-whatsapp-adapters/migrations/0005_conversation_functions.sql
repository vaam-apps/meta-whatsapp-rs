-- Two functions of `PostgresConversationStore`: `purge_before` and
-- `trim_conversations` each become one call, one round trip instead of four
-- (BEGIN, the purge lock, the statement, COMMIT), with the same lock, taken
-- the same way, and the same statements.
--
-- A template like 0001 to 0004: the brace-wrapped placeholder becomes the
-- table prefix before the migration runs.
--
-- Only functions are added: no table, column or index changes, so an
-- instance of the previous revision keeps working beside them (it runs the
-- same statements from its own transaction, under the same lock), but its
-- `migrate` then refuses the database (`VersionMissing(5)`).
--
-- The names carry a version and are stable identifiers: replicas of two
-- releases run side by side while a deploy rolls, so a later change to a
-- function is a new `_v2` created by a later migration, never a CREATE OR
-- REPLACE of one a previous release calls. Tables resolve as the adapter's
-- statements' do, in the caller's `search_path` (no `SET search_path`), and
-- the functions run with the caller's rights (SECURITY INVOKER).
--
-- PL/pgSQL, because the purge lock must be held before the statement takes
-- its snapshot: a VOLATILE function takes a fresh snapshot for each of its
-- statements (under READ COMMITTED), as the separate statements of a
-- transaction do; the two scopes (one business number, or every number) are
-- two statements each, as before, so each keeps its own plan.
--
-- The purge lock is `('{prefix}conversations'::regclass::oid::int4, 0)`,
-- exclusive: a stable identifier that the adapter's `erase_all` takes shared
-- (`sql/postgres/conversation/erase_lock_purge.sql`). A purge or a trim takes
-- its rows' locks in the order of its plan (the `ts` index oldest first, the
-- conversation's index newest first, a sequential scan by position), so two
-- of them, or one and an erasure, would otherwise deadlock: they take turns.

-- `purge_before`: deletes what is older than `cutoff`, of business number
-- `number_id` (NULL: every number). The summaries are locked in key order
-- before they are deleted: the order `append_synced` updates them in, so a
-- purge and a history chunk never deadlock. A message recorded while a purge
-- runs is not waited for: one older than the cutoff (a late history chunk)
-- may be kept, its summary purged, until the next purge.
CREATE FUNCTION {prefix}conversation_purge_v1(
    cutoff TIMESTAMPTZ, number_id TEXT,
    OUT messages BIGINT, OUT conversations BIGINT, OUT window_events BIGINT,
    OUT thread_owners BIGINT, OUT contact_removals BIGINT)
LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_advisory_xact_lock('{prefix}conversations'::regclass::oid::int4, 0);
    IF number_id IS NULL THEN
        WITH m AS (DELETE FROM {prefix}messages WHERE ts < cutoff RETURNING 1),
        c AS (DELETE FROM {prefix}conversations WHERE (phone_number_id, contact) IN (
            SELECT phone_number_id, contact FROM {prefix}conversations
            WHERE last_message_at < cutoff
            ORDER BY phone_number_id, contact FOR UPDATE
        ) RETURNING 1),
        w AS (DELETE FROM {prefix}window_events WHERE ts < cutoff RETURNING 1),
        o AS (DELETE FROM {prefix}thread_owners WHERE since < cutoff RETURNING 1),
        r AS (DELETE FROM {prefix}synced_contacts WHERE removed AND synced_at < cutoff RETURNING 1)
        SELECT (SELECT count(*) FROM m), (SELECT count(*) FROM c),
            (SELECT count(*) FROM w), (SELECT count(*) FROM o), (SELECT count(*) FROM r)
        INTO messages, conversations, window_events, thread_owners, contact_removals;
    ELSE
        WITH m AS (DELETE FROM {prefix}messages
            WHERE ts < cutoff AND phone_number_id = number_id RETURNING 1),
        c AS (DELETE FROM {prefix}conversations WHERE (phone_number_id, contact) IN (
            SELECT phone_number_id, contact FROM {prefix}conversations
            WHERE last_message_at < cutoff AND phone_number_id = number_id
            ORDER BY phone_number_id, contact FOR UPDATE
        ) RETURNING 1),
        w AS (DELETE FROM {prefix}window_events
            WHERE ts < cutoff AND phone_number_id = number_id RETURNING 1),
        o AS (DELETE FROM {prefix}thread_owners
            WHERE since < cutoff AND phone_number_id = number_id RETURNING 1),
        r AS (DELETE FROM {prefix}synced_contacts
            WHERE removed AND synced_at < cutoff AND phone_number_id = number_id RETURNING 1)
        SELECT (SELECT count(*) FROM m), (SELECT count(*) FROM c),
            (SELECT count(*) FROM w), (SELECT count(*) FROM o), (SELECT count(*) FROM r)
        INTO messages, conversations, window_events, thread_owners, contact_removals;
    END IF;
END
$$;

-- `trim_conversations`: keeps the newest `keep_last` rows of each
-- conversation of business number `number_id` (NULL: every number). The rows
-- are ranked newest first by `(ts, id)` per conversation (the history's
-- order, which `messages_conversation_idx` holds), and those ranked beyond
-- the cap are deleted by id: rows of the statement's snapshot only, so a
-- message appended meanwhile is never one of them. For one number, the
-- deletion is restricted to it too, so that it reads that number's rows, on
-- the conversation index, rather than every row of the table. A summary goes
-- when its latest message did: matched on `last_message_id` under FOR UPDATE,
-- which reads the summary again once a concurrent append's update of it
-- commits, so a summary an append moved to its newer message no longer
-- matches and stays. The summaries are locked in key order, as the purge's
-- are.
CREATE FUNCTION {prefix}conversation_trim_v1(
    keep_last BIGINT, number_id TEXT,
    OUT messages BIGINT, OUT conversations BIGINT)
LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_advisory_xact_lock('{prefix}conversations'::regclass::oid::int4, 0);
    IF number_id IS NULL THEN
        WITH ranked AS (
            SELECT id, row_number() OVER (
                PARTITION BY phone_number_id, contact ORDER BY ts DESC, id DESC
            ) AS n
            FROM {prefix}messages
        ), m AS (
            DELETE FROM {prefix}messages AS t USING ranked AS r
            WHERE t.id = r.id AND r.n > keep_last
            RETURNING t.id, t.phone_number_id, t.contact
        ), c AS (DELETE FROM {prefix}conversations WHERE (phone_number_id, contact) IN (
            SELECT s.phone_number_id, s.contact FROM {prefix}conversations AS s
            JOIN m ON s.phone_number_id = m.phone_number_id AND s.contact = m.contact
                AND s.last_message_id = m.id
            ORDER BY s.phone_number_id, s.contact FOR UPDATE OF s
        ) RETURNING 1)
        SELECT (SELECT count(*) FROM m), (SELECT count(*) FROM c)
        INTO messages, conversations;
    ELSE
        WITH ranked AS (
            SELECT id, row_number() OVER (
                PARTITION BY phone_number_id, contact ORDER BY ts DESC, id DESC
            ) AS n
            FROM {prefix}messages WHERE phone_number_id = number_id
        ), m AS (
            DELETE FROM {prefix}messages AS t USING ranked AS r
            WHERE t.id = r.id AND r.n > keep_last AND t.phone_number_id = number_id
            RETURNING t.id, t.phone_number_id, t.contact
        ), c AS (DELETE FROM {prefix}conversations WHERE (phone_number_id, contact) IN (
            SELECT s.phone_number_id, s.contact FROM {prefix}conversations AS s
            JOIN m ON s.phone_number_id = m.phone_number_id AND s.contact = m.contact
                AND s.last_message_id = m.id
            ORDER BY s.phone_number_id, s.contact FOR UPDATE OF s
        ) RETURNING 1)
        SELECT (SELECT count(*) FROM m), (SELECT count(*) FROM c)
        INTO messages, conversations;
    END IF;
END
$$;
