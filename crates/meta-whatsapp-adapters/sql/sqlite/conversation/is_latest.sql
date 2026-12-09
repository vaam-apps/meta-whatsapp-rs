-- Whether a message is its conversation's latest (the summary's).
-- ?1 phone_number_id, ?2 contact, ?3 the message's id.
SELECT EXISTS (SELECT 1 FROM {prefix}conversations
  WHERE phone_number_id = ?1 AND contact = ?2 AND last_message_id = ?3)
