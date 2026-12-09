-- The synced contacts (not kept removals) naming an identity by any of
-- their four ids, for `identities`' walk.
-- ?1 phone_number_id, ?2 the identity.
SELECT contact, user_id, parent_user_id, phone_number FROM {prefix}synced_contacts
WHERE phone_number_id = ?1 AND removed = 0
  AND (contact = ?2 OR user_id = ?2 OR parent_user_id = ?2 OR phone_number = ?2)
