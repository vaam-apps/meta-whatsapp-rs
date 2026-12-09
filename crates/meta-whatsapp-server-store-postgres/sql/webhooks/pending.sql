-- How many deliveries are pending, and the oldest due one's time. The
-- partial index on pending rows answers it alone.
-- $1 now.
SELECT count(*) AS pending,
       min(next_attempt_at) FILTER (WHERE next_attempt_at <= $1) AS oldest_due
FROM wa_server_webhook_deliveries WHERE status = 'pending'
