-- trim_conversations, one number, step 1 of 2: the summaries. One number's
-- scope reads that number's range of the index.
-- ?1 the rows each conversation keeps, ?2 the business number.
-- Each conversation's rows ranked newest first by `(ts, id)`, the
-- history's order (`messages_conversation_idx`): the summaries whose
-- latest message ranks beyond the cap are deleted first (their ranking must
-- see the rows before they go), then those messages, in one write
-- transaction, so both statements rank the same rows. The `ranked` CTE is
-- written out in the four trim/*.sql files and must stay identical in each
-- but for its scope.
WITH ranked AS (SELECT phone_number_id, contact, id, row_number() OVER (
    PARTITION BY phone_number_id, contact ORDER BY ts DESC, id DESC) AS n
  FROM {prefix}messages WHERE phone_number_id = ?2)
DELETE FROM {prefix}conversations
WHERE (phone_number_id, contact, last_message_id) IN
  (SELECT phone_number_id, contact, id FROM ranked WHERE n > ?1)
