-- Reset a conversation's unread count.
-- ?1 phone_number_id, ?2 contact.
UPDATE {prefix}conversations SET unread = 0 WHERE phone_number_id = ?1 AND contact = ?2
