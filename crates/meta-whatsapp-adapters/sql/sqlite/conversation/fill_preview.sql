-- The summary's preview follows a filled placeholder when it is the
-- conversation's latest message.
-- ?1 phone_number_id, ?2 contact, ?3 the message's id, ?4 its text (bytes).
UPDATE {prefix}conversations SET last_text_utf8 = ?4
WHERE phone_number_id = ?1 AND contact = ?2 AND last_message_id = ?3
