-- When the contact last wrote (the window's start), from the summary.
-- ?1 phone_number_id, ?2 contact.
SELECT last_inbound_at FROM {prefix}conversations
WHERE phone_number_id = ?1 AND contact = ?2
