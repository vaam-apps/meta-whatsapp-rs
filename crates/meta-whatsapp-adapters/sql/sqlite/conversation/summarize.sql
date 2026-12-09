-- Fold a stored message into its conversation's summary: the latest by
-- `(ts, id)`, the window and the unread count.
-- ?1 phone_number_id, ?2 contact, ?3 the message's ts (unix µs), ?4 its id,
-- ?5 its text (bytes); ?6 / ?7: what the row adds to the window and the
-- unread count (NULL and 0 but for a live inbound message).
-- `newer`, the comparison `(excluded.last_message_at, excluded.last_message_id)
-- > (last_message_at, last_message_id)`, is written out three times below
-- and must stay identical in each.
INSERT INTO {prefix}conversations (phone_number_id, contact, last_message_at,
  last_message_id, last_text_utf8, last_inbound_at, unread)
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
ON CONFLICT (phone_number_id, contact) DO UPDATE SET
  last_message_at = CASE WHEN (excluded.last_message_at, excluded.last_message_id)
      > (last_message_at, last_message_id) THEN excluded.last_message_at
    ELSE last_message_at END,
  last_message_id = CASE WHEN (excluded.last_message_at, excluded.last_message_id)
      > (last_message_at, last_message_id) THEN excluded.last_message_id
    ELSE last_message_id END,
  last_text_utf8 = CASE WHEN (excluded.last_message_at, excluded.last_message_id)
      > (last_message_at, last_message_id) THEN excluded.last_text_utf8
    ELSE last_text_utf8 END,
  last_inbound_at = CASE WHEN excluded.last_inbound_at IS NULL THEN last_inbound_at
    WHEN last_inbound_at IS NULL THEN excluded.last_inbound_at
    ELSE max(last_inbound_at, excluded.last_inbound_at) END,
  unread = unread + excluded.unread
