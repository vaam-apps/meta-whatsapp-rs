# Service: Doctor and operations

Part of [Run the service: meta-whatsapp-server](../server.md).

## Check a deployment: doctor

`meta-whatsapp-server doctor` reads the environment as `serve` does and
reports what would stop the service, or stop Meta's events and the
tokens from reaching it: one line per check, `OK`, `WARN`, `FAIL` or
`SKIP` (not checked, and why), then the counts. It exits non-zero when a
check failed, so a deploy job can run it before `serve`. It only reads:
no migration runs, the vault re-encrypts nothing, every Graph call is a
`GET`, and no secret is printed (variables are named, URLs shown
without their credentials, Meta's failures by code).

| Check | Fails when |
| --- | --- |
| `config.<VARIABLE>` | `serve` would refuse the variable. Every refusal is listed, not only the first: doctor replaces the refused variable with an accepted value and reads again (a replacement can hide a problem only the value you meant would show) |
| `config`, `config.WA_APP_SECRET`, `config.binds`, … | never: what was read, without a secret's value; warnings for a throwaway vault key, a `WA_GRAPH_ENDPOINT` that is not Meta's, no `WA_APP_ID` |
| `database` | the build lacks the backend's feature, or the database does not answer |
| `database.migrations` | (Postgres) a service migration is pending with `WA_SERVER_MIGRATE=skip` (a warning with `auto`, as `serve` applies it), a recorded one differs from this binary's, or one was left half-applied. Read with `SELECT`s; the library's history is counted, its versions not compared |
| `webhooks.subscription` | `GET /{app-id}/subscriptions` (with the app token) shows no active `whatsapp_business_account` subscription |
| `webhooks.fields` | `messages` or `account_update` is not subscribed; the other fields behind the service's event types (`account_alerts`, `account_review_update`, `business_capability_update`, the template and number updates, `security`, `user_preferences`) warn when missing |
| `token.partner` | (Solution Partner mode) `debug_token` says `WA_PARTNER_SYSTEM_TOKEN` is invalid, expired or another app's |
| `token.waba.<id>` | a bound WABA has no token in the vault, one the vault keys cannot open, or one `debug_token` says is invalid, expired (a warning within 7 days), another app's, without `whatsapp_business_management` or `whatsapp_business_messaging`, or granted for other WABAs |
| `webhooks.waba.<id>` | the app is not among the WABA's `subscribed_apps`: Meta sends nothing for its numbers (attach it again) |
| `otp.default_tenant` | never (with `WA_SERVER_OTP_DEFAULT_TENANT` set): it warns when the tenant named does not exist, is suspended, has no OTP settings, or no longer holds their sending number, since the tenants without settings of their own then get `409 otp_not_configured`; skipped on memory storage |

The Graph checks need `WA_APP_ID` (they skip without it) and an accepted
configuration. The WABA checks walk the first 100 bound WABAs, two calls
each, and skip on memory storage (the running service's records are in
its own process). A refused configuration still checks the database when
`DATABASE_URL` reads.

```text
$ meta-whatsapp-server doctor
FAIL config.WA_APP_SECRET: WA_APP_SECRET is required
FAIL config.WA_OTP_PEPPER: WA_OTP_PEPPER must be at least 32 bytes
OK   database: Postgres reachable
WARN database.migrations: service migrations 3 are pending: `serve` applies them at start (WA_SERVER_MIGRATE=auto)
SKIP webhooks.subscription: the configuration is refused
SKIP token.wabas: the configuration is refused
2 failed, 1 warnings, 1 ok, 2 skipped
```

## Operations

- `/livez` answers while the process runs; `/readyz` fails when Postgres
  does not answer or after `SIGTERM` (the listeners stop accepting at the
  same moment: keep a preStop delay in Kubernetes if the load balancer
  must see the replica unready first).
- Limits, per listener: a request head must arrive within 10 s (slow
  clients are cut off), 256 connections on the public listener and
  4,096 on the internal one (more wait), every request is answered
  within 55 s (past it, `504 timeout` with `may_have_been_sent: true`),
  and a connection that takes no byte of its answer for 60 s (a client
  that stopped reading a live stream or a download) is closed.
- `/metrics` (Prometheus) counts requests by listener, method, route
  template, status and error code, their duration, failed Graph calls by
  code, idempotent repeats by outcome (`replayed`, `reused`,
  `in_progress`, `outcome_unknown`), rate-limited requests by class,
  Meta's deliveries by outcome (`delivered`, `unauthenticated`,
  `payload_too_large`, `slow_body`, `busy`: the replica at capacity,
  `in_flight`: a run of them means recording outlasts the 60 s lease,
  `failed`), recorded events by type and audience (`tenant`,
  `operator`), duplicates and recording failures by stage, OTP issues
  and checks by outcome (`wa_server_otp_outcomes_total`), token-expiry
  events by outcome (`wa_server_token_expiry_events_total`: `recorded`,
  `failed`), and the live
  event streams open on the replica (`wa_server_event_streams_open`),
  and the webhooks-out backlog: `wa_server_webhooks_out_pending_deliveries`
  (deliveries pending, every endpoint's) and
  `wa_server_webhooks_out_oldest_due_age_seconds` (how long the oldest due
  one has waited, `0` when none is), two gauges with no label, read from the
  store when scraped (at most 2 s; a slow store leaves the last values). A
  silent receiver shows as the first rising and the second growing: alert
  on the age;
  never an id, a number, a code or a key.
- Expired idempotency records are purged every 10 minutes by one replica
  at a time, with the outbox's housekeeping.
- Logs are JSON, one line per request with its id (`X-Request-Id`, echoed
  or generated), route template (never the raw path), tenant, the public
  id of the key that made it, status and duration; every change an
  operator makes is also an `audit` event (action, admin key id, the
  tenant, key or WABA touched), and so is a tenant's template deletion
  (with the key's id). No secret, token, message text or phone number is
  logged, and no webhook body or event content (an operator-only event
  is logged by type, size and digest); refused deliveries at most once a
  minute per reason; Meta's error texts only at `debug`.
- Idempotency records keep each kept answer for
  `WA_SERVER_IDEMPOTENCY_TTL`: a send's holds the recipient's phone
  number, WhatsApp id or BSUID, in plain text. Database encryption at
  rest is yours.
- Known limit: key digests are unpeppered SHA-256 of random 256-bit
  secrets. Nobody can reverse one, but whoever can write the database's
  keys table can plant a key: guard write access to it.
- `SIGTERM` fails `/readyz`, stops both listeners from accepting and gives
  open requests `WA_SERVER_SHUTDOWN_GRACE`; every live event stream ends
  at once with `event: shutdown`, so its client resumes on another
  replica.
