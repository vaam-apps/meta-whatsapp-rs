-- `PostgresConversationStore::erase_all` under `ErasureMode::Delete`, its
-- deletion, under its locks: in one statement over one snapshot, everything
-- kept about the person on a business number, and their messages in other
-- conversations (a group's) deleted. Returns the counts: messages,
-- conversations, window events, thread owners, synced contacts, identity
-- links, group messages.
-- $1 business number, $2 the erased ids (text[]), $3 the tombstone's kind
-- (`StoredMessage::REVOKED`, bytes), which the recomputed summaries skip,
-- $4 the erased ids that are not empty (text[]), which a synced contact's
-- other ids and a link's sides are matched on (an empty one names no one).
--
-- The messages go first (the order `fill_placeholder.sql` takes a message
-- and its summary in). `g` is the person's messages in conversations keyed
-- by someone else: disjoint from `m`'s rows (their conversation is not one of
-- the ids), and so are the summaries it rewrites from `c`'s. Those messages
-- are the number's, so its lock covers them too.
--
-- Everything but `g` and the summaries it rewrites is written out in
-- `erase_redacting.sql` and `erase_deleting.sql`: keep them identical.
WITH m AS (DELETE FROM {prefix}messages
  WHERE phone_number_id = $1 AND contact = ANY($2) RETURNING 1),
c AS (DELETE FROM {prefix}conversations
  WHERE phone_number_id = $1 AND contact = ANY($2) RETURNING 1),
w AS (DELETE FROM {prefix}window_events
  WHERE phone_number_id = $1 AND contact = ANY($2) RETURNING 1),
o AS (DELETE FROM {prefix}thread_owners
  WHERE phone_number_id = $1 AND contact = ANY($2) RETURNING 1),
p AS (DELETE FROM {prefix}synced_contacts WHERE phone_number_id = $1
  AND (contact = ANY($2) OR user_id = ANY($4) OR parent_user_id = ANY($4)
    OR phone_number = ANY($4)) RETURNING 1),
l AS (DELETE FROM {prefix}identity_links WHERE phone_number_id = $1
  AND (previous = ANY($4) OR current = ANY($4)) RETURNING 1),
-- A conversation whose latest message went follows its latest remaining one
-- (never a tombstone), or loses its summary.
g AS (DELETE FROM {prefix}messages
  WHERE phone_number_id = $1 AND sender = ANY($2) AND NOT (contact = ANY($2))
  RETURNING id, contact),
gc AS (SELECT DISTINCT s.contact FROM {prefix}conversations AS s JOIN g
  ON s.phone_number_id = $1 AND s.contact = g.contact AND s.last_message_id = g.id),
gl AS (SELECT DISTINCT ON (r.contact) r.contact, r.ts, r.id, r.text_utf8
  FROM {prefix}messages AS r JOIN gc ON r.phone_number_id = $1 AND r.contact = gc.contact
  WHERE r.kind_utf8 <> $3 AND NOT EXISTS (SELECT 1 FROM g WHERE g.id = r.id)
  ORDER BY r.contact, r.ts DESC, r.id COLLATE "C" DESC),
su AS (UPDATE {prefix}conversations AS s SET last_message_at = gl.ts,
  last_message_id = gl.id, last_text_utf8 = gl.text_utf8 FROM gl
  WHERE s.phone_number_id = $1 AND s.contact = gl.contact),
sd AS (DELETE FROM {prefix}conversations AS s USING gc
  WHERE s.phone_number_id = $1 AND s.contact = gc.contact
    AND NOT EXISTS (SELECT 1 FROM gl WHERE gl.contact = gc.contact))
SELECT (SELECT count(*) FROM m), (SELECT count(*) FROM c),
  (SELECT count(*) FROM w), (SELECT count(*) FROM o), (SELECT count(*) FROM p),
  (SELECT count(*) FROM l), (SELECT count(*) FROM g)
