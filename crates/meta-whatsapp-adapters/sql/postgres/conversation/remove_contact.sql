-- `PostgresConversationStore::remove_contact`: record a contact's removal;
-- true when a contact was there and the removal was stored.
-- $1 business number, $2 contact, $3 the removal's time.
--
-- The removal replaces the row (or takes the key's place) with its time
-- alone, unless the stored row is later, so a late `add` older than it is
-- refused; reads skip those rows. `prior`, read (and locked) first, says
-- whether a contact was there.
WITH prior AS (
  SELECT removed FROM {prefix}synced_contacts
  WHERE phone_number_id = $1 AND contact = $2 AND synced_at <= $3
  FOR UPDATE
), removal AS (
  INSERT INTO {prefix}synced_contacts AS p (phone_number_id, contact, synced_at, removed)
  VALUES ($1, $2, $3, true)
  ON CONFLICT (phone_number_id, contact) DO UPDATE SET
    full_name_utf8 = NULL, first_name_utf8 = NULL, phone_number = NULL,
    user_id = NULL, parent_user_id = NULL, username_utf8 = NULL,
    synced_at = EXCLUDED.synced_at, removed = true
  WHERE p.synced_at <= EXCLUDED.synced_at
  RETURNING 1
)
SELECT EXISTS (SELECT 1 FROM prior WHERE NOT removed)
  AND EXISTS (SELECT 1 FROM removal)
