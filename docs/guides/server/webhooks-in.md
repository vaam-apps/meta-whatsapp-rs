# Service: Receiving Meta's webhooks

Part of [Run the service: meta-whatsapp-server](../server.md).

## Receiving Meta's webhooks

One callback URL per Meta app receives every merchant's events: point
the app at the public listener, and the service routes each event to the
tenant that owns its number.

**1. Point the Meta app at the service.** In the App Dashboard
(WhatsApp, Configuration), set the callback URL to
`https://<your public host>/webhooks/meta` and the verify token to
`WA_VERIFY_TOKEN`'s value; Meta's check (`GET /webhooks/meta`) answers
the challenge. Subscribe the fields you need (`messages` and `account_update` at least;
`meta-whatsapp-server doctor` names the ones missing).
Attaching a WABA subscribes the app to it (Embedded Signup will too, M3):
without that, Meta sends nothing for its numbers.

Your ingress must pass bodies of 3 MiB untouched (no decompression, no
rewriting: the signature covers the raw bytes), buffer each request
before it reaches the service (slow clients stay at the ingress), wait
longer than the slowest delivery, and **admit to `/webhooks/meta` (and
`/webhooks/flows/…`) only Meta's webhook IP ranges, or mutual TLS with Meta's client
certificate**. A signature is only checked once a body is read, and
anyone can send a well-formed one: without that filter, anyone on the
internet makes the service read bodies. The app secret signs every
tenant's deliveries: whoever holds it can forge any tenant's events.

**2. What the service does with a delivery** (`POST /webhooks/meta`):

- `401` without a well-formed `X-Hub-Signature-256` (before reading the
  body), or when no app secret produced it (`WA_APP_SECRET`, or
  `WA_APP_SECRET_PREVIOUS` while rotating); `413` past 3 MiB; `408` when
  the body takes over 15 s to arrive.
- A replica reads at most 64 deliveries at once and records at most 4
  (its pool of 10 connections keeps room for API calls): past that,
  `503` and Meta retries. So does a delivery whose tenant's events stay
  locked over 2 s by others being recorded.
- Each event is claimed for 60 s in the shared store: a delivery another
  replica is handling right now answers `503` and Meta retries; one
  already recorded is acknowledged without being recorded again.
- **Routing is an allow-list.** An event naming a business phone number
  goes to the tenant that number is bound to (and only when Meta names the
  WABA the service bound it under); one naming only a WABA (template
  reviews, account and quality updates) to the WABA's tenant; and only
  if Meta dated it no earlier than the second the WABA was attached in,
  so a WABA moved to another tenant does not bring the first one's late
  dated events along. After such a move, an event of the attaching's own
  second (and of `WA_SERVER_MOVE_SKEW_MARGIN` after it) goes to no
  tenant, as it may be the first one's; a WABA attached for the first
  time keeps the events of its first second. Errors, history chunks and
  group updates without a date carry no date to compare: after a WABA
  moved to another tenant, they go to no tenant for 7 days and an hour
  after the move (`WA_SERVER_UNDATED_AFTER_MOVE`), since Meta may be
  redelivering the first one's; otherwise they go to whoever holds the
  number or WABA when they arrive (a WABA attached for the first time
  gets its history sync). A tenant deleted and created again under the
  same id counts as another tenant. It is recorded in the inbox first,
  then in the event outbox.
- **Operator-only events** are recorded without a tenant, never shown to
  one, logged with their size and digest and counted
  (`wa_server_webhook_events_total{audience="operator"}`): events of a
  number or WABA no tenant holds, a field the library does not type
  (`unknown`), a signed body that is not a webhook (`unparsed`), partner
  solution updates, any event type the service has not reviewed yet
  (none today: Conversation Routing's `standby_observed` and
  `thread_control_changed`, and `user_action_reported`, a marketing
  message's click, reach their number's tenant since roadmap M2d),
  events Meta dated before the WABA's attaching (or, after a move from
  another tenant, in its second), undated events within the window
  after such a move, and replays (dated more than 7 days and an hour ago, what the dedup
  markers remember). A rising
  count usually means a WABA is subscribed but not attached.
- `200` once every event is recorded; `500` when recording failed: Meta
  retries the batch at once, then with decreasing frequency for up to 7
  days (`webhooks/create-webhook-endpoint`), the events already recorded
  are acknowledged as duplicates, and neither the inbox nor the outbox
  records one twice. An event that fails every time (a permanent sink
  error) holds its whole batch back for those 7 days, after which Meta
  drops it: the events after it in the same body are lost with it
  ([OPEN_QUESTIONS.md](../../../OPEN_QUESTIONS.md) #30: the library's dead
  letters, roadmap L21a, take only an error a sink classifies as
  permanent, and the service's classifies none; watch
  `wa_server_webhook_sink_failures_total`).
- Errors and bodies that are not webhooks carry no id: they are told
  apart by the body they came in and their place in it, for an hour
  (design D23, a coordinator's decision that stands under the owner's
  delegation). This
  assumes Meta redelivers the same bytes, which Meta does not document.
  The same body again after that hour is recorded again, as a new event
  with its own id (the same error can legitimately recur): an outage
  longer than an hour, the database answering `500` while Meta retries,
  records the batch's errors twice, under new ids.

**3. Poll the events** with a key holding the `events` scope:

```bash
curl -sS "http://127.0.0.1:8081/v1/events?limit=100" -H "Authorization: Bearer $KEY"
curl -sS "http://127.0.0.1:8081/v1/events?after=18342&types=message_received,status_updated" \
  -H "Authorization: Bearer $KEY"
```

The answer is `{"data": [...], "next_after": 18350}`. Store `next_after`
and pass it as `after` next time: it is the last event's `sequence` when
more follow (poll again at once), else the tenant's newest sequence (wait
a little). Each tenant has its own sequence, increasing (with gaps)
for its events alone; a tenant created again under a deleted tenant's id
goes on after the deleted one's last sequence. Omitting `after` starts
at the oldest event kept. Each event is an envelope:

```json
{"id": "evt_3f9c…", "sequence": 18342, "type": "message_received", "api_version": "v1",
 "tenant_id": "merchant-42", "phone_number_id": "106540352242922", "waba_id": "102290129340398",
 "received_at": "2026-09-25T10:00:01Z", "truncated": false,
 "data": {"event": "message_received", "message": {"id": "wamid.…", "type": "text", "…": "…"}}}
```

`data` is meta-whatsapp-rs's `WebhookEvent` JSON (Meta's fields,
normalized; key customers by `contact.user_id`, the BSUID, since
`wa_id` may be absent). Deduplicate on `id` (an event recorded again,
Meta's late retry or a replay, keeps its id, unless `WA_APP_SECRET` was
rotated in between: ids are derived with it) and order on `sequence`;
what your backend does per message (an order confirmation), make
idempotent on the message id too (`data.message.id`), as a last guard.
Filter with `types` (comma-separated, or repeated) and `phone_number_id`;
a page stops before 8 MiB of `data` (history syncs are large). A
filtered poll's `next_after` moves past the events the filter left out
(to the tenant's newest sequence when no more match), so keep one cursor
per filter set (`types`, `phone_number_id`): a cursor saved by one
filter skips, for another, what the first left out. A cursor
older than what was purged, by retention or with a deleted tenant of the
same id, is `410 cursor_expired`: resynchronise (from the inbox, when it
lands in M2) and start again without `after`. A cursor past the tenant's
newest sequence (a restored database) is `422` on `after`.

The types (`KnownEventType` in the OpenAPI document) only grow within
v1: switch on the ones you handle and let any other fall to a default.
Among them since roadmap M2d:

- `standby_observed`: a copy of a thread your number observes without
  owning it (Conversation Routing): the customer's message, the owner's
  send, or its status. Never answer one: the inbox records the
  customer's message as a window event (no unread message) and the
  thread as another app's, so a free-form reply is `409
  thread_owned_elsewhere` until the thread comes back (or the number's
  `WA_SERVER_INBOX_REPLY_CHECKS` turn that check off).
- `thread_control_changed`: the thread was passed to you
  (`data.update.type: control_passed`) or taken from you
  (`control_taken`); the inbox's reply check follows it.
- `user_action_reported`: a customer clicked a marketing message's body
  or call-to-action (Meta names neither the customer nor the message:
  `data.action` holds the click's time, the component, and Meta's
  `click_id`, `tracking_token` and `product_id`).
- The service's own events about your numbers, whose `data` names the
  number and its WABA only: `number_connected` (attached or onboarded
  through Embedded Signup, its token stored: also after a
  reconnection), `number_disconnected` (with `data.reason`:
  `tenant_disconnected` for your `DELETE /v1/wabas/{waba_id}`,
  `operator_unbound` for the operator's unbind, `partner_app_uninstalled`
  and `account_deleted` when Meta's `account_update` offboards the WABA;
  more reasons may come: default on one you do not know),
  `number_reconnect_required` (Meta refused the number's token: calls on
  it answer `409 reconnect_required` until it is attached again). Each
  comes once per binding of the number: a token refused again before a
  reconnection records no second one. They tell you when to look, not
  the state itself: an event is recorded just before its change, so a
  change that then fails (a `503` your retry finishes) leaves it; a
  retried attach can repeat `number_connected`; and
  `number_reconnect_required` is best effort. `GET /v1/numbers` is the
  state: read it when one comes (design D81).
- `token_expiring`, the service's own about a stored token (roadmap M3e):
  the token of one of your WABAs expires within the lead time
  (`WA_SERVER_TOKEN_EXPIRY_LEAD`, 7 days by default; `off` turns it off), so
  run Embedded Signup again before then, or your calls answer `409
  reconnect_required`. `data` is `{event, waba_id, expires_at}` (RFC 3339,
  UTC): ids and the time only. You get one per token and expiry (a token
  stored anew has a new expiry, so it is told again), only for your own
  WABAs, and none for a token that expired before the service saw it. The
  counter `wa_server_token_expiry_events_total{outcome}` is the
  operator's. The lead may not exceed `WA_SERVER_OUTBOX_RETENTION`.

**4. One event by id.** `GET /v1/events/{id}` answers one of the
tenant's events, whole, as polling does: what a webhook delivery that
left a large `data` out (`truncated: true`, M2c) refers to. Another
tenant's id, an operator-only event's, one past retention and an id
that is no event's (`evt_` and 32 hex digits) are all `404 not_found`,
alike.

**5. Or follow them live** (Server-Sent Events, roadmap M2b), with the
same key and scope:

```bash
curl -sSN "http://127.0.0.1:8081/v1/events/stream?types=message_received" \
  -H "Authorization: Bearer $KEY" -H "Last-Event-ID: 18342"
curl -sSN "http://127.0.0.1:8081/v1/numbers/106540352242922/events/stream" \
  -H "Authorization: Bearer $KEY"
```

```text
event: whatsapp
id: 18343
data: {"id":"evt_…","sequence":18343,"type":"message_received",…}

: keepalive
```

- Each `whatsapp` frame's `id` is the event's `sequence` and its `data`
  the envelope above. A `: keepalive` comment comes every 15 s while
  nothing happens.
- **Resume** with `Last-Event-ID: <the last id you got>` (an
  `EventSource` sends it on its own when it reconnects) or `?after=`;
  the header wins. The stream sends exactly the events after it, on any
  replica, then the new ones. Without either it starts with the next
  event: catch up on history with `GET /v1/events` first, then stream
  from its `next_after`. The cursor is checked before the stream starts:
  below what was purged, `410 cursor_expired` (resynchronise, start
  again without one); past the tenant's newest sequence, `422` on
  `Last-Event-ID` or `after`.
- The filters are polling's: `types`, `phone_number_id` (or the
  number's own route, `/v1/numbers/{pn}/events/stream`, `404` for a
  number the tenant does not hold). Operator-only events are never
  streamed.
- **The stream can end** with one last frame, both with
  `data: {"after": <the last sequence it sent>}`: `event: lagged` when
  your client took nothing for 30 s while 1 MiB (or 64 frames) waited
  for it (what waited is dropped: it comes again when you resume), or
  when events after its cursor were purged before it got them; `event:
  shutdown` when the replica stops. Reconnect with `Last-Event-ID` set
  to that `after` (after `lagged` on a purge, the reconnection answers
  `410`: reload). It ends with no last frame once its key is revoked or
  expires, or the tenant is suspended or deleted (checked again before
  each read, within a second, or within 15 s on an idle stream): the
  reconnection answers `401` or `403`.
- At most 20 streams per tenant on a replica (number streams included)
  and 1,000 in all (`WA_SERVER_STREAMS_PER_TENANT`,
  `WA_SERVER_STREAMS_PER_REPLICA`): the next is `429 too_many_streams`,
  with `Retry-After: 5`. A stream gives its place back when it ends,
  even when its client never reads the last frame. Opening one counts
  once against the tenant's `read` budget.
- Browsers cannot send the key (`EventSource` sends no `Authorization`):
  relay the stream through your backend (design D3).
- Several replicas: each holds one `LISTEN` connection of its own on
  the database (outside its pool), and an event recorded by any replica
  wakes every replica's streams through Postgres `NOTIFY` on the channel
  `wa_server_events`. A wake-up is only that: every stream also reads
  the outbox every 15 s, so a notification lost (a connection dropped, a
  replica restarting) delays an event by 15 s at most and loses none.
  Two deployments sharing one database hear each other's wake-ups,
  which only cost a read.

**Restoring the database.** A point-in-time restore rolls the tenants'
sequences back: the events recorded after it are numbered again from
the restore point, so a sequence an integrator already saw can name
another event. The `422` above only catches a cursor still ahead when
it polls; one that polls after new events have passed it skips them
without an error. After a restore, tell every integrator to resynchronise
and reset their cursors (poll without `after`), as after `410`.

Events are kept `WA_SERVER_OUTBOX_RETENTION` (7 days by default, the
outbox's own setting: design D10 sets retention per store); every replica runs housekeeping
every 10 minutes, one at a time, which also deletes the expired webhook
dedup markers. Deleting a tenant deletes its events (design D22, a
coordinator's decision that stands under the owner's delegation), and
takes it out of every platform key's allowed tenants (D24,
likewise): a tenant created again with the same id starts with neither.
No route or command edits a platform key's allowed tenants, so mint a new
platform key for a tenant created again (a key allowing every tenant,
`*`, allows it at once).
