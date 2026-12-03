# Service: Webhooks out

Part of [Run the service: meta-whatsapp-server](../server.md).

## Webhooks out

For a backend that would rather receive than poll or hold a stream (a
Medusa store), the service pushes each tenant's events to URLs of its
own, signed the [Standard Webhooks](https://www.standardwebhooks.com/)
way (design §4.4; roadmap M2c). The operator sets two things:

- `WA_SERVER_DATA_KEY` (`openssl rand -base64 32`, kept out of the
  database like the vault key): the endpoints' signing secrets are sealed
  under it. Without it on Postgres, every webhook endpoint route answers
  `409 webhooks_not_configured` and nothing is delivered.
- `WA_SERVER_WEBHOOK_ALLOWED_DESTINATIONS`: where endpoints may point.
  A URL is `https` (plain `http` only with `WA_SERVER_ENV=development`),
  carries no user name or password, and its host is listed by name, or
  every address it resolves to is inside a listed CIDR. Private,
  loopback and link-local addresses pass only inside a listed CIDR (list
  `10.0.0.0/8`, say, for a Medusa in the same cluster); unspecified,
  multicast and the clouds' metadata addresses never do. The host is
  looked up when the endpoint is made and again at every attempt, and the
  attempt connects to the address it checked: a host that later resolves
  to a private address is refused then (`destination_refused`), nothing
  sent. Allow egress to those destinations. A listed CIDR lets every
  tenant reach every host and port inside it (each seeing the status its
  attempt got): list the receivers' own addresses, not a whole cluster's.

A platform key may add `"tenants": ["merchant-a", "merchant-b"]` (one to
ten) to the creation: the endpoint, still the `WA-Tenant`'s, then
receives exactly those tenants' events (name the `WA-Tenant` too to get
its own), each delivery one tenant's event (`tenant_id` in the body). A
tenant key sending `tenants` gets `422`; naming a tenant the key may not
name, or that does not exist, `403`. Only a platform key that may name all
of them reaches the endpoint afterwards (a tenant key finds it `404`);
`PATCH` with `tenants` replaces the list. A deleted tenant leaves the
list and its deliveries go; the list never grows by itself. `"*"` is not
built.
The endpoint counts toward the `WA-Tenant`'s ten endpoints, and a tenant
key of that tenant cannot see or delete it; create such endpoints once
every replica runs the release that has `tenants` (an older replica would
let a tenant key of the owner change the URL).

A tenant (scope `webhooks`) makes an endpoint:

```bash
curl -s -X POST http://127.0.0.1:8081/v1/webhook-endpoints \
  -H "Authorization: Bearer $TENANT_KEY" -H 'Content-Type: application/json' \
  -d '{"url": "https://shop.example.com/hooks/whatsapp", "types": ["message_received", "status_updated"]}'
```

The answer (`201`) carries its `id` and its `secret` (`whsec_…`), shown
this once: store it. The endpoint receives the tenant's events of those
types recorded from then on (10 endpoints a tenant,
`409 webhook_endpoint_limit_reached` past it).

- **Each delivery** is a `POST` of the envelope `GET /v1/events/{id}`
  answers, with `webhook-id` (the event's `id`: deduplicate on it),
  `webhook-timestamp` and `webhook-signature` (`v1,<base64 HMAC-SHA256>`
  over `id.timestamp.body`, the body's exact bytes). Verify it with any
  Standard Webhooks library, or as the events skill's example does, and
  refuse a timestamp over 5 minutes off. An event whose `data` is over
  256 KiB arrives with `data: null` and `truncated: true`: fetch it whole
  with `GET /v1/events/{id}`.
- **Answer 2xx within 10 s.** Anything else (a redirect included: it is
  never followed) is a failure, retried after 10 s, doubling to an hour a
  step, for 72 h (`WA_SERVER_WEBHOOK_RETRY_WINDOW`); then the delivery is
  `failed`, and an endpoint that failed the whole window is turned off
  (`enabled: false`, `disabled_reason: failing`): `PATCH` it
  `{"enabled": true}` once fixed, and it resumes from where it stopped,
  within the outbox's retention. At most 1 KiB of your answer is read.
  Deliveries come at least once and in no order: order on `sequence`.
- **Rotate** with `POST /v1/webhook-endpoints/{id}/rotate-secret`: the new
  secret is shown once, and for 24 hours every delivery carries two
  signatures, the new one first; accept either until
  `previous_secret_expires_at`.
- **Check** with `POST …/{id}/test`: a `ping` (`{"type": "ping", …}`),
  attempted once; `GET …/{id}/deliveries` lists the attempts, newest
  first (status, attempts, the last one's status, error and duration, the
  next one's time; no bodies), and `POST …/deliveries/{delivery_id}/retry`
  sends one again.

Every replica dispatches: a delivery is claimed by one of them under a
lease, so a replica that stops mid-attempt leaves it to another after a
minute (`WA_SERVER_WEBHOOK_LEASE`; the replicas' clocks must agree
within it). One slow receiver holds at most 4 attempts a replica; a
tenant, 8; a replica, 32 (`WA_SERVER_WEBHOOK_IN_FLIGHT…`). A platform key's endpoint is the tenant's it acts as
(`WA-Tenant`): make one per tenant.

### Rotating the data key

The signing secrets are sealed under `WA_SERVER_DATA_KEY`. To replace it:

1. Give **every replica** the new key (`WA_SERVER_DATA_KEY`, with a new
   `WA_SERVER_DATA_KEY_ID`) and the old one in
   `WA_SERVER_DATA_PREVIOUS_KEYS`, and deploy. Until every replica runs
   the new key, one still on the old one seals new and rotated secrets
   under it. Deliveries keep verifying: a previous key opens what it
   sealed.
2. Run `meta-whatsapp-server webhooks reseal` (or call `POST
   /v1/admin/webhooks/reseal` with an admin key). It walks every endpoint
   of every tenant, enabled or not, and seals its secret and previous
   secret again under the new key, a page at a time. Each row is written
   only if it is still the one the walk read, so a secret rotation
   landing meanwhile is not overwritten. It prints
   `N endpoints walked, R re-sealed, C already current, S skipped by a
   concurrent change, U unreadable` (the route answers `{endpoints,
   resealed, current, changed, failed}`): counts and endpoint ids,
   never a secret. The route is cut at the 55 s request deadline
   (`504 timeout`, part of the endpoints done); the command has none.
3. Repeat until a run reports 0 skipped and 0 unreadable (the command
   exits non-zero until then). A repeat re-seals nothing already under the
   new key, so the last run also confirms it: `re-sealed` is 0. An
   unreadable endpoint is one whose secret no listed key opens: list the
   key that sealed it, or delete the endpoint and make it again. On
   Postgres, `SELECT count(*) FROM wa_server_webhook_endpoints WHERE
   secret NOT LIKE 'v1.<new id>.%' OR previous_secret NOT LIKE
   'v1.<new id>.%'` answers 0 as well.
4. Remove the old key from `WA_SERVER_DATA_PREVIOUS_KEYS` and deploy. The
   command never removes a key.

A key removed before step 3 is clean strands the secrets sealed under it:
the endpoint's deliveries then fail to sign until it is deleted and made
again.
