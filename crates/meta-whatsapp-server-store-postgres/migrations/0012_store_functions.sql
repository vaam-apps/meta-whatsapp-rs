-- meta-whatsapp-server, migration 12: the store's functions. Each runs, in
-- one call, the statements a transaction of the backend ran one round
-- trip at a time, in the same order, with the same locks and answers
-- (each statement of a plpgsql function takes its own snapshot, as each
-- statement of that transaction did). No table changes: expand-only, like
-- every migration of the service (docs/design/server.md, section 2.4). No
-- trigger calls them, so a replica of the previous release never runs
-- them. sqlx records this file's checksum: never edit it once released, a
-- comment included.
--
-- The names are stable identifiers, each with its version: a later change
-- of one is a new `_v2` created by a later migration beside it, never a
-- `CREATE OR REPLACE` of a function a release calls (two releases run side
-- by side during a rolling deploy). They resolve the tables as the
-- backend's statements do, by the caller's `search_path` (no `SET
-- search_path`). The names are stable identifiers, confirmed by the owner
-- on 2026-12-09 (docs/architecture.md).
--
-- The statements that call them are the backend's `sql/` files.

-- `PgStore::delete_tenant`: the tenant, locked `FOR UPDATE` (a binding
-- locks it `FOR KEY SHARE`, so the two serialize), unless it holds a
-- WABA. Its keys, idempotency records and events go with it (ON DELETE
-- CASCADE), and the tombstones of the WABAs it was unbound from forget it
-- (ON DELETE SET NULL: a tenant created again under its id is another
-- tenant to them, roadmap S2b); its event stream records them purged, so
-- a tenant created later with the same id goes on after them and an old
-- cursor is `410 cursor_expired`; and a platform key allowed it does not
-- carry the allowance over to that tenant. Answers `not_found`,
-- `has_wabas` (nothing written) or `deleted`.
CREATE FUNCTION wa_server_tenant_delete_v1(p_id text) RETURNS text
LANGUAGE plpgsql AS $$
BEGIN
    PERFORM 1 FROM wa_server_tenants WHERE id = p_id FOR UPDATE;
    IF NOT FOUND THEN
        RETURN 'not_found';
    END IF;
    PERFORM 1 FROM wa_server_wabas WHERE tenant_id = p_id LIMIT 1;
    IF FOUND THEN
        RETURN 'has_wabas';
    END IF;
    DELETE FROM wa_server_tenants WHERE id = p_id;
    UPDATE wa_server_api_keys SET allowed_tenants = array_remove(allowed_tenants, p_id)
    WHERE p_id = ANY(allowed_tenants);
    UPDATE wa_server_event_streams SET purged_through = last_sequence WHERE stream = p_id;
    RETURN 'deleted';
END;
$$;

-- `PgStore::claim_idempotency_key` on a tenant's key. A released key has
-- no row; an expired one is replaced. Between the insert that found a
-- live row and the read of it, the row may be released: then claim again
-- (a few times: each round, another request made progress). Answers one
-- row, `claimed` true, or `claimed` false and the live row; no row when
-- the key kept changing.
CREATE FUNCTION wa_server_idempotency_claim_v1(
    p_tenant text, p_key text, p_request_sha256 bytea, p_claim text,
    p_lease_secs double precision, p_ttl_secs double precision)
RETURNS TABLE (claimed boolean, request_sha256 bytea, state text, lease_expired boolean,
               response_status integer, response_body bytea)
LANGUAGE plpgsql AS $$
#variable_conflict use_column
DECLARE
    v_claim text;
BEGIN
    FOR v_round IN 1..3 LOOP
        INSERT INTO wa_server_idempotency (tenant_id, idempotency_key, request_sha256,
            claim, state, lease_until, expires_at)
        VALUES (p_tenant, p_key, p_request_sha256, p_claim, 'in_progress',
            now() + make_interval(secs => p_lease_secs),
            now() + make_interval(secs => p_ttl_secs))
        ON CONFLICT (tenant_id, idempotency_key) DO UPDATE SET
            request_sha256 = EXCLUDED.request_sha256, claim = EXCLUDED.claim,
            state = 'in_progress', lease_until = EXCLUDED.lease_until,
            response_status = NULL, response_body = NULL, created_at = now(),
            expires_at = EXCLUDED.expires_at
        WHERE wa_server_idempotency.expires_at <= now()
        RETURNING claim INTO v_claim;
        IF FOUND THEN
            RETURN QUERY SELECT true, NULL::bytea, NULL::text, NULL::boolean,
                NULL::integer, NULL::bytea;
            RETURN;
        END IF;
        RETURN QUERY SELECT false, r.request_sha256, r.state, r.lease_until <= now(),
            r.response_status, r.response_body
        FROM wa_server_idempotency r
        WHERE r.tenant_id = p_tenant AND r.idempotency_key = p_key AND r.expires_at > now();
        IF FOUND THEN
            RETURN;
        END IF;
    END LOOP;
    RETURN;
END;
$$;

-- `wa_server_idempotency_claim_v1` on an operator's key, in
-- `wa_server_admin_idempotency` (migration 10): the same statements on
-- the other table. Keep the two identical but for the table.
CREATE FUNCTION wa_server_admin_idempotency_claim_v1(
    p_tenant text, p_key text, p_request_sha256 bytea, p_claim text,
    p_lease_secs double precision, p_ttl_secs double precision)
RETURNS TABLE (claimed boolean, request_sha256 bytea, state text, lease_expired boolean,
               response_status integer, response_body bytea)
LANGUAGE plpgsql AS $$
#variable_conflict use_column
DECLARE
    v_claim text;
BEGIN
    FOR v_round IN 1..3 LOOP
        INSERT INTO wa_server_admin_idempotency (tenant_id, idempotency_key, request_sha256,
            claim, state, lease_until, expires_at)
        VALUES (p_tenant, p_key, p_request_sha256, p_claim, 'in_progress',
            now() + make_interval(secs => p_lease_secs),
            now() + make_interval(secs => p_ttl_secs))
        ON CONFLICT (tenant_id, idempotency_key) DO UPDATE SET
            request_sha256 = EXCLUDED.request_sha256, claim = EXCLUDED.claim,
            state = 'in_progress', lease_until = EXCLUDED.lease_until,
            response_status = NULL, response_body = NULL, created_at = now(),
            expires_at = EXCLUDED.expires_at
        WHERE wa_server_admin_idempotency.expires_at <= now()
        RETURNING claim INTO v_claim;
        IF FOUND THEN
            RETURN QUERY SELECT true, NULL::bytea, NULL::text, NULL::boolean,
                NULL::integer, NULL::bytea;
            RETURN;
        END IF;
        RETURN QUERY SELECT false, r.request_sha256, r.state, r.lease_until <= now(),
            r.response_status, r.response_body
        FROM wa_server_admin_idempotency r
        WHERE r.tenant_id = p_tenant AND r.idempotency_key = p_key AND r.expires_at > now();
        IF FOUND THEN
            RETURN;
        END IF;
    END LOOP;
    RETURN;
END;
$$;

-- `PgEventStore::insert` (the outbox's insert; its module's documentation
-- says why each step is so). A connection of the pool the API shares
-- waits at most 2 s for a lock (security review M2): the function's
-- `lock_timeout`, for its call only. The guard's rules are the core's
-- (`RouteGuard`): for a dated event, the second its binding must have
-- begun before, without a previous tenant (`p_first_onboarding`) and with
-- one (`p_after_move`); for an undated one, the instant a previous tenant
-- must have left by (`p_undated_moved_by`, NULL under `CurrentHolder`).
-- Answers the row's sequence and tenant, or no row when the dedup key is
-- stored already.
CREATE FUNCTION wa_server_event_insert_v1(
    p_id text, p_dedup_key text, p_tenant text, p_phone_number_id text, p_waba_id text,
    p_event_type text, p_data text, p_data_bytes integer, p_first_onboarding bigint,
    p_dedup_until timestamptz, p_guard_number text, p_guard_waba text, p_after_move bigint,
    p_undated_moved_by timestamptz, p_media_id text, p_contacts text[],
    p_dedup_now timestamptz)
RETURNS TABLE (sequence bigint, tenant_id text)
LANGUAGE plpgsql SET lock_timeout = '2s' AS $$
#variable_conflict use_column
BEGIN
    -- A keyless event's earlier occurrence whose dedup window ended (both
    -- on the webhook pipeline's clock) gives the key up and keeps its row:
    -- this one is a new occurrence, not a redelivery. A statement of its
    -- own, so the insert below sees the key free. A library key's row
    -- (`dedup_until` null) never gives it up.
    IF p_dedup_key IS NOT NULL AND p_dedup_now IS NOT NULL THEN
        UPDATE wa_server_events SET dedup_key = NULL
        WHERE dedup_key = p_dedup_key AND dedup_until <= p_dedup_now;
    END IF;
    -- 1. The tenant, while the binding the event was routed by (its
    --    number, under the WABA it was bound under; else its WABA) still
    --    names it, and that WABA's binding is one the event may reach: the
    --    port's `RouteGuard`, the CASE over the binding's row (written out
    --    twice, `nw` and `w`: keep the two identical). A dated event's
    --    binding began before `p_first_onboarding`'s second when the WABA
    --    had no previous tenant, before `p_after_move`'s when it had one;
    --    an undated event reaches a binding with a previous tenant only
    --    once that tenant left by `p_undated_moved_by` (always without
    --    it). Locked, so an unbinding waits for this commit (a number's
    --    WABA cannot go while the number is locked: deleting it deletes
    --    the number).
    -- 2. Nothing when the dedup key is stored (no sequence drawn).
    -- 3. The stream's next sequence: its row stays locked until the
    --    commit, so the stream's inserts commit in order.
    RETURN QUERY
    WITH owner AS (
      SELECT CASE
        WHEN p_tenant IS NULL THEN NULL
        WHEN p_guard_number IS NOT NULL THEN (
          SELECT n.tenant_id FROM wa_server_numbers n
          WHERE n.phone_number_id = p_guard_number AND n.tenant_id = p_tenant
            AND n.waba_id = p_guard_waba
            AND EXISTS (
              SELECT 1 FROM wa_server_wabas nw
              WHERE nw.waba_id = n.waba_id AND nw.tenant_id = p_tenant
                AND (CASE
                  WHEN p_first_onboarding IS NULL THEN (
                    p_undated_moved_by IS NULL
                    OR nw.previous_tenant_unbound_at IS NULL
                    OR nw.previous_tenant_unbound_at <= p_undated_moved_by)
                  WHEN nw.previous_tenant_unbound_at IS NULL
                    THEN nw.attached_at < to_timestamp(p_first_onboarding)
                  ELSE nw.attached_at < to_timestamp(p_after_move)
                END))
          FOR KEY SHARE)
        ELSE (
          SELECT w.tenant_id FROM wa_server_wabas w
          WHERE w.waba_id = p_guard_waba AND w.tenant_id = p_tenant
            AND (CASE
              WHEN p_first_onboarding IS NULL THEN (
                p_undated_moved_by IS NULL
                OR w.previous_tenant_unbound_at IS NULL
                OR w.previous_tenant_unbound_at <= p_undated_moved_by)
              WHEN w.previous_tenant_unbound_at IS NULL
                THEN w.attached_at < to_timestamp(p_first_onboarding)
              ELSE w.attached_at < to_timestamp(p_after_move)
            END)
          FOR KEY SHARE)
      END AS tenant_id
    ), fresh AS (
      SELECT owner.tenant_id FROM owner
      WHERE p_dedup_key IS NULL
         OR NOT EXISTS (SELECT 1 FROM wa_server_events WHERE dedup_key = p_dedup_key)
    ), drawn AS (
      INSERT INTO wa_server_event_streams AS s (stream, last_sequence)
      SELECT COALESCE(fresh.tenant_id, ''), 1 FROM fresh
      ON CONFLICT (stream) DO UPDATE SET last_sequence = s.last_sequence + 1
      RETURNING s.last_sequence
    )
    INSERT INTO wa_server_events
    (tenant_id, sequence, id, dedup_key, dedup_until, phone_number_id, waba_id,
     event_type, data, data_bytes, media_id, contacts)
    SELECT fresh.tenant_id, drawn.last_sequence, p_id, p_dedup_key, p_dedup_until,
           p_phone_number_id, p_waba_id, p_event_type, p_data::json, p_data_bytes,
           p_media_id, p_contacts
    FROM fresh, drawn
    ON CONFLICT (dedup_key) DO NOTHING RETURNING sequence, tenant_id;
END;
$$;

-- `PgWebhookStore::create_endpoint`. The tenant's row locked `FOR
-- UPDATE`, which serializes creations (and the tenant's deletion) with
-- it, its endpoints counted under that lock; the named tenants, if any,
-- locked `FOR SHARE`: a named tenant is not deleted until this commits
-- (its deletion would wait), and one gone already is refused, nothing
-- created. Answers one row: `outcome` (`no_such_tenant`, `limit_reached`,
-- `named_tenant_gone`: nothing written; or `created`), and for `created`
-- the endpoint and its named tenants with their cursors, in tenant order.
CREATE FUNCTION wa_server_webhook_endpoint_create_v1(
    p_id text, p_tenant text, p_url text, p_event_types text[], p_secret text,
    p_cursor bigint, p_now timestamptz, p_named_tenants text[], p_named_cursors bigint[],
    p_max bigint)
RETURNS TABLE (outcome text, endpoint wa_server_webhook_endpoints,
               named_tenant_ids text[], named_cursors bigint[])
LANGUAGE plpgsql AS $$
DECLARE
    v_found bigint;
BEGIN
    PERFORM 1 FROM wa_server_tenants WHERE id = p_tenant FOR UPDATE;
    IF NOT FOUND THEN
        outcome := 'no_such_tenant';
        RETURN NEXT;
        RETURN;
    END IF;
    IF (SELECT count(*) FROM wa_server_webhook_endpoints WHERE tenant_id = p_tenant)
        >= p_max THEN
        outcome := 'limit_reached';
        RETURN NEXT;
        RETURN;
    END IF;
    IF p_named_tenants IS NOT NULL THEN
        SELECT count(*) INTO v_found FROM (
            SELECT id FROM wa_server_tenants WHERE id = ANY(p_named_tenants) FOR SHARE
        ) named;
        IF v_found <> cardinality(p_named_tenants) THEN
            outcome := 'named_tenant_gone';
            RETURN NEXT;
            RETURN;
        END IF;
    END IF;
    INSERT INTO wa_server_webhook_endpoints
    (id, tenant_id, url, event_types, enabled, secret, cursor, created_at, updated_at,
     named_tenants)
    VALUES (p_id, p_tenant, p_url, p_event_types, true, p_secret, p_cursor, p_now, p_now,
            p_named_tenants IS NOT NULL)
    RETURNING * INTO endpoint;
    INSERT INTO wa_server_webhook_endpoint_tenants (endpoint_id, tenant_id, cursor)
    SELECT p_id, u.tenant, u.named_cursor FROM unnest(p_named_tenants, p_named_cursors)
        WITH ORDINALITY AS u(tenant, named_cursor, n)
    ORDER BY u.n;
    SELECT array_agg(c.tenant_id ORDER BY c.tenant_id), array_agg(c.cursor ORDER BY c.tenant_id)
    INTO named_tenant_ids, named_cursors
    FROM wa_server_webhook_endpoint_tenants c WHERE c.endpoint_id = p_id;
    outcome := 'created';
    RETURN NEXT;
END;
$$;

-- `PgWebhookStore::fan_out`: a fan-out is once. The row holding the
-- stream's cursor, locked `FOR UPDATE` while it is `p_from` (re-checked
-- by Postgres after a wait): the endpoint's own (an endpoint of its
-- tenant's own events), or the tenant's row of an endpoint of named
-- tenants. Then the deliveries, in order (one array per column, the same
-- length; an event already delivered to the endpoint is skipped), and the
-- cursor moved to `p_to`. Answers false, nothing written, when the cursor
-- is not `p_from`.
CREATE FUNCTION wa_server_webhook_fan_out_v1(
    p_endpoint text, p_tenant text, p_from bigint, p_to bigint,
    p_ids text[], p_event_ids text[], p_sequences bigint[], p_event_types text[],
    p_created_ats timestamptz[], p_give_up_ats timestamptz[])
RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE
    v_own boolean;
BEGIN
    PERFORM 1 FROM wa_server_webhook_endpoints
    WHERE id = p_endpoint AND tenant_id = p_tenant AND cursor = p_from AND NOT named_tenants
    FOR UPDATE;
    v_own := FOUND;
    IF NOT v_own THEN
        PERFORM 1 FROM wa_server_webhook_endpoint_tenants
        WHERE endpoint_id = p_endpoint AND tenant_id = p_tenant AND cursor = p_from
        FOR UPDATE;
        IF NOT FOUND THEN
            RETURN false;
        END IF;
    END IF;
    INSERT INTO wa_server_webhook_deliveries
    (id, endpoint_id, tenant_id, event_id, sequence, event_type, status,
     next_attempt_at, give_up_at, created_at)
    SELECT d.id, p_endpoint, p_tenant, d.event_id, d.sequence, d.event_type, 'pending',
           d.created_at, d.give_up_at, d.created_at
    FROM unnest(p_ids, p_event_ids, p_sequences, p_event_types, p_created_ats, p_give_up_ats)
        WITH ORDINALITY AS d(id, event_id, sequence, event_type, created_at, give_up_at, n)
    ORDER BY d.n
    ON CONFLICT (endpoint_id, event_id) DO NOTHING;
    IF v_own THEN
        UPDATE wa_server_webhook_endpoints SET cursor = p_to WHERE id = p_endpoint;
    ELSE
        UPDATE wa_server_webhook_endpoint_tenants SET cursor = p_to
        WHERE endpoint_id = p_endpoint AND tenant_id = p_tenant;
    END IF;
    RETURN true;
END;
$$;

-- `PgWebhookStore::settle`: a settlement names the claim's token. The
-- delivery, while that claim holds it and it is pending: its lease and
-- claim cleared, the attempt counted (or not), its new status and next
-- attempt. Then, for an attempt that counts, its endpoint's failure
-- tracking: a delivery clears `failing_since`; a failure sets it if unset
-- and, when the endpoint has been failing since before
-- `p_disable_if_failing_since`, disables it (`failing`). Answers false,
-- nothing written, when the claim no longer holds the delivery.
CREATE FUNCTION wa_server_webhook_settle_v1(
    p_delivery text, p_claim text, p_counted boolean, p_started_at timestamptz,
    p_duration_ms integer, p_last_status integer, p_last_error text, p_status text,
    p_next_attempt_at timestamptz, p_delivered boolean,
    p_disable_if_failing_since timestamptz, p_now timestamptz)
RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE
    v_endpoint text;
BEGIN
    UPDATE wa_server_webhook_deliveries SET
      claim = NULL, lease_until = NULL,
      attempts = attempts + CASE WHEN p_counted THEN 1 ELSE 0 END,
      last_attempt_at = CASE WHEN p_counted THEN p_started_at ELSE last_attempt_at END,
      last_duration_ms = CASE WHEN p_counted THEN p_duration_ms ELSE last_duration_ms END,
      last_status = CASE WHEN p_counted THEN p_last_status ELSE last_status END,
      last_error = p_last_error, status = p_status, next_attempt_at = p_next_attempt_at
    WHERE id = p_delivery AND claim = p_claim AND status = 'pending'
    RETURNING endpoint_id INTO v_endpoint;
    IF NOT FOUND THEN
        RETURN false;
    END IF;
    IF p_counted THEN
        IF p_delivered THEN
            UPDATE wa_server_webhook_endpoints SET failing_since = NULL WHERE id = v_endpoint;
        ELSE
            UPDATE wa_server_webhook_endpoints SET
              failing_since = COALESCE(failing_since, p_started_at),
              disabled_reason = CASE WHEN enabled AND p_disable_if_failing_since IS NOT NULL
                AND COALESCE(failing_since, p_started_at) <= p_disable_if_failing_since
                THEN 'failing' ELSE disabled_reason END,
              updated_at = CASE WHEN enabled AND p_disable_if_failing_since IS NOT NULL
                AND COALESCE(failing_since, p_started_at) <= p_disable_if_failing_since
                THEN p_now ELSE updated_at END,
              enabled = CASE WHEN p_disable_if_failing_since IS NOT NULL
                AND COALESCE(failing_since, p_started_at) <= p_disable_if_failing_since
                THEN false ELSE enabled END
            WHERE id = v_endpoint;
        END IF;
    END IF;
    RETURN true;
END;
$$;
