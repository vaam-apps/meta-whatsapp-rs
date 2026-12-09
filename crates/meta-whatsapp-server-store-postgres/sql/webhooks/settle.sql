-- Settle a claimed delivery's attempt: one call of migration 12's
-- `wa_server_webhook_settle_v1` (the delivery, while the claim holds it,
-- then its endpoint's failure tracking, in one transaction). Answers
-- false, nothing written, when the claim no longer holds it.
-- $1 the delivery, $2 the claim's token, $3 whether the attempt counts,
-- $4 when it started, $5 its duration in ms, $6 the HTTP status (or NULL),
-- $7 the error (or NULL), $8 the new status, $9 the next attempt (or
-- NULL), $10 whether it was delivered, $11 the time before which an
-- endpoint failing since disables it (or NULL: never), $12 now.
SELECT wa_server_webhook_settle_v1($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
