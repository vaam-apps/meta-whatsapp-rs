-- A binding's numbers that the WABA had and the list lacks are released,
-- each leaving its tombstone in the same statement (migration 5's
-- trigger).
-- $1 the WABA, $2 the numbers it keeps (text[]).
DELETE FROM wa_server_numbers WHERE waba_id = $1 AND NOT (phone_number_id = ANY($2))
