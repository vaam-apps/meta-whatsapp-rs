-- `PostgresConversationStore::identities`: every identity of the person `$2`
-- names on one business number, `$2` included.
-- $1 business number, $2 the identity.
--
-- The closure from `$2`: a synced contact (not a kept removal) naming an
-- identity found adds its four, a link its other side. An empty identity
-- names no one: it is never followed nor found. `UNION` drops what was found
-- already, so it ends.
WITH RECURSIVE ids(id) AS (
  SELECT $2::text COLLATE "C"
  UNION
  SELECT n.id FROM ids CROSS JOIN LATERAL (
    SELECT v.id FROM {prefix}synced_contacts AS p, LATERAL (VALUES (p.contact),
      (p.user_id), (p.parent_user_id), (p.phone_number)) AS v(id)
    WHERE p.phone_number_id = $1 AND NOT p.removed
      AND ids.id IN (p.contact, p.user_id, p.parent_user_id, p.phone_number)
    UNION ALL
    SELECT l.previous FROM {prefix}identity_links AS l
    WHERE l.phone_number_id = $1 AND l.current = ids.id
    UNION ALL
    SELECT l.current FROM {prefix}identity_links AS l
    WHERE l.phone_number_id = $1 AND l.previous = ids.id
  ) AS n(id) WHERE ids.id <> '' AND n.id <> ''
)
SELECT id FROM ids
