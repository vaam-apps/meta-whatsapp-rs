-- Redact an erased person's message in someone else's conversation: no
-- content, no error, no sender.
-- ?1 phone_number_id, ?2 id, ?3 `StoredMessage::ERASED`'s bytes.
UPDATE {prefix}messages SET kind_utf8 = ?3, text_utf8 = NULL, payload_json = '{}',
  error_json = NULL, sender = NULL
WHERE phone_number_id = ?1 AND id = ?2
