-- Who owns a thread.
-- ?1 phone_number_id, ?2 contact.
-- The owner's column list is the one `owner_from_row` reads: identical in
-- set_thread_owner.sql and thread_owner.sql.
SELECT owner, role, app_id, since FROM {prefix}thread_owners
WHERE phone_number_id = ?1 AND contact = ?2
