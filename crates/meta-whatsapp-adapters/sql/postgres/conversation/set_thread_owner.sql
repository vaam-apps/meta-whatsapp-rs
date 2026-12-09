-- `PostgresConversationStore::set_thread_owner`: store a conversation's
-- thread ownership unless the stored one is later; one row when stored.
-- $1 business number, $2 contact, $3 owner (`ThreadOwner`'s serde name),
-- $4 role or NULL, $5 app id or NULL, $6 since.
--
-- The update applies only when the stored record is not later, so the rule
-- holds under concurrency without a read.
INSERT INTO {prefix}thread_owners AS o (phone_number_id, contact, owner, role, app_id, since)
VALUES ($1, $2, $3, $4, $5, $6)
ON CONFLICT (phone_number_id, contact) DO UPDATE SET
  owner = EXCLUDED.owner, role = EXCLUDED.role, app_id = EXCLUDED.app_id,
  since = EXCLUDED.since
WHERE EXCLUDED.since >= o.since
RETURNING 1 AS stored
