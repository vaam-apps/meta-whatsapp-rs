-- Make a settled delivery of an endpoint pending again, due now; a
-- pending one is left as it is.
-- $1 the delivery, $2 the endpoint, $3 now, $4 when to give up.
UPDATE wa_server_webhook_deliveries SET status = 'pending', next_attempt_at = $3,
  give_up_at = $4, lease_until = NULL, claim = NULL
WHERE id = $1 AND endpoint_id = $2 AND status <> 'pending'
