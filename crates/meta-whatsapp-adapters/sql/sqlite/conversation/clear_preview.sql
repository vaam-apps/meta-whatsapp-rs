-- Clear a conversation's preview (its latest message was redacted).
-- ?1 phone_number_id, ?2 contact.
UPDATE {prefix}conversations SET last_text_utf8 = NULL
WHERE phone_number_id = ?1 AND contact = ?2
