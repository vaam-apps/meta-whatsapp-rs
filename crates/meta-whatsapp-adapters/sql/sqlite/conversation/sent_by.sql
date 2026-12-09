-- The messages a person sent in a number's conversations (a group's), by
-- `StoredMessage::sender`, for an erasure.
-- ?1 phone_number_id, ?2 the sender.
SELECT id, contact FROM {prefix}messages WHERE phone_number_id = ?1 AND sender = ?2
