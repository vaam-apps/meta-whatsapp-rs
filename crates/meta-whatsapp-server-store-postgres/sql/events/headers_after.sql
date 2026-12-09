-- A page of a tenant's event headers, with its stream's bounds
-- (`PgEventStore::headers_after`, roadmap M2l). One statement (one
-- snapshot with the bounds), and only the columns a header names: `data`
-- (stored out of line once large) is never selected, so its pages are not
-- read. One row more than the limit tells `more`; the scan streams over
-- the primary key's order and the `LIMIT` stops it. An empty page is one
-- row of bounds, its header columns NULL.
-- $1 the tenant (its stream), $2 after this sequence (NULL: from the
-- purged prefix), $3 the event types (NULL: all), $4 the limit.
WITH bounds AS (
  SELECT COALESCE(max(purged_through), 0) AS purged_through,
         COALESCE(max(last_sequence), 0) AS high_water
  FROM wa_server_event_streams WHERE stream = $1
), page AS (
  SELECT e.sequence, e.id, e.tenant_id, e.event_type
  FROM wa_server_events e, bounds b
  WHERE e.stream = $1 AND e.sequence > COALESCE($2::bigint, b.purged_through)
    AND ($3::text[] IS NULL OR e.event_type = ANY($3))
  ORDER BY e.sequence LIMIT $4 + 1
)
SELECT b.purged_through, b.high_water,
       p.sequence, p.id, p.tenant_id, p.event_type
FROM bounds b LEFT JOIN page p ON true
ORDER BY p.sequence
