-- `PostgresConversationStore::fill_media_placeholder`: give a media
-- placeholder its content, and the conversation's preview when it is the
-- latest message; returns how many messages were filled (0 or 1).
-- $1 id, $2 business number, $3 kind (UTF-8 bytes), $4 text (UTF-8 bytes) or
-- NULL, $5 payload (JSON text), $6 the placeholder's kind, as bytes
-- (`kind_utf8` is compared byte for byte), $7 the `deleted` status, which a
-- placeholder is never filled in.
--
-- Data-modifying CTEs always run to completion, whether or not the final
-- SELECT reads them. Two concurrent fills cannot both apply: the second
-- finds the row no longer a placeholder, and a concurrent revoke either
-- comes first (the fill finds it deleted) or marks the filled row deleted.
-- It locks the message, then its summary: the order an erasure takes them in.
WITH filled AS (
  UPDATE {prefix}messages SET kind_utf8 = $3, text_utf8 = $4, payload_json = $5::json
  WHERE id = $1 AND phone_number_id = $2 AND kind_utf8 = $6 AND status <> $7
  RETURNING id, phone_number_id, contact, text_utf8
), preview AS (
  UPDATE {prefix}conversations AS c SET last_text_utf8 = f.text_utf8
  FROM filled f
  WHERE c.phone_number_id = f.phone_number_id AND c.contact = f.contact
    AND c.last_message_id = f.id
)
SELECT count(*) FROM filled
