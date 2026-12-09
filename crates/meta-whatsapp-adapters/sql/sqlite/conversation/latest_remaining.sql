-- A conversation's latest remaining message, never a tombstone: what its
-- summary follows after a deletion.
-- ?1 phone_number_id, ?2 contact, ?3 `StoredMessage::REVOKED`'s bytes: a
-- tombstone is never the summary's.
SELECT ts, id, text_utf8 FROM {prefix}messages
WHERE phone_number_id = ?1 AND contact = ?2 AND kind_utf8 <> ?3
ORDER BY ts DESC, id DESC LIMIT 1
