-- `PostgresConversationStore::link_identity`: store a link between two
-- identities once; one row when it was new.
-- $1 business number, $2 the previous identity, $3 the current one, $4 time.
INSERT INTO {prefix}identity_links (phone_number_id, previous, current, ts)
VALUES ($1, $2, $3, $4)
ON CONFLICT (phone_number_id, previous, current) DO NOTHING
RETURNING 1 AS linked
