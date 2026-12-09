-- Make a conversation's summary follow a message (its latest remaining).
-- ?1 phone_number_id, ?2 contact, ?3 ts (unix µs), ?4 id, ?5 text (bytes).
UPDATE {prefix}conversations SET last_message_at = ?3, last_message_id = ?4,
  last_text_utf8 = ?5
WHERE phone_number_id = ?1 AND contact = ?2
