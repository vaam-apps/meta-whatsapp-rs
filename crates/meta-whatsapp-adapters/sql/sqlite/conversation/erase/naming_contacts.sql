-- Erase the synced contacts naming an erased person by another of their ids.
-- ?1 phone_number_id, ?2 the person's id (never empty: an empty id names
-- no one).
DELETE FROM {prefix}synced_contacts WHERE phone_number_id = ?1
  AND (user_id = ?2 OR parent_user_id = ?2 OR phone_number = ?2)
