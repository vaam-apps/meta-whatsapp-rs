-- Fill a media placeholder with the message it stands for; returns the
-- conversation's contact when a placeholder was filled.
-- ?1 phone_number_id, ?2 id, ?3 kind (bytes), ?4 text (bytes),
-- ?5 payload (JSON text); ?6: the placeholder kind, as bytes; ?7: the
-- `deleted` status, which a placeholder is never filled in.
UPDATE {prefix}messages SET kind_utf8 = ?3, text_utf8 = ?4, payload_json = ?5
WHERE phone_number_id = ?1 AND id = ?2 AND kind_utf8 = ?6 AND status <> ?7
RETURNING contact
