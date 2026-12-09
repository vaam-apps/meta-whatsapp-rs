-- Delete the events older than a cutoff and record each stream purged
-- through them. No lock of its own (housekeeping holds its turn): two
-- purges at once delete a row once (the second finds it gone), and
-- `purged_through` only moves forward (`GREATEST`). Per stream, the
-- prefix of sequences up to its newest event past the cutoff: a clock step
-- never leaves an older event behind a purged one. Answers how many rows
-- went.
-- $1 the age, in milliseconds.
WITH cut AS (
  SELECT stream, max(sequence) AS through FROM wa_server_events
  WHERE created_at < clock_timestamp() - $1::bigint * interval '1 millisecond'
  GROUP BY stream
), gone AS (
  DELETE FROM wa_server_events e USING cut
  WHERE e.stream = cut.stream AND e.sequence <= cut.through
  RETURNING 1
), marked AS (
  UPDATE wa_server_event_streams s
  SET purged_through = GREATEST(s.purged_through, cut.through)
  FROM cut WHERE s.stream = cut.stream
  RETURNING 1
)
SELECT count(*) FROM gone
