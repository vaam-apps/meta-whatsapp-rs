-- Record who owns a thread. The update applies only when the stored record
-- is not later; a row is affected when the record was stored.
-- ?1 phone_number_id, ?2 contact, ?3 owner, ?4 role, ?5 app_id,
-- ?6 since (unix µs).
-- The owner's column list is the one `owner_from_row` reads: identical in
-- set_thread_owner.sql and thread_owner.sql.
INSERT INTO {prefix}thread_owners (phone_number_id, contact, owner, role, app_id, since)
VALUES (?1, ?2, ?3, ?4, ?5, ?6)
ON CONFLICT (phone_number_id, contact) DO UPDATE SET
  owner = excluded.owner, role = excluded.role, app_id = excluded.app_id,
  since = excluded.since
WHERE excluded.since >= since
