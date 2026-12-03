# Service: Storage, tenants and keys

Part of [Run the service: meta-whatsapp-server](../server.md).

### Storage and migrations

Postgres holds everything: the library's tables (`wa_kv`, the inbox's
`wa_messages`, `wa_conversations`, `wa_window_events`, `wa_thread_owners`,
`wa_synced_contacts` and `wa_identity_links`) and the service's (`wa_server_tenants`,
`wa_server_api_keys`, `wa_server_wabas`, `wa_server_numbers`,
`wa_server_waba_tombstones` (each WABA's last unbinding, which tells a
move from a first onboarding), `wa_server_idempotency`, the event outbox
`wa_server_events` and its per-tenant `wa_server_event_streams`), each
with its own migration history. `serve` and `migrate` run both under an
advisory lock, so replicas starting together never interleave them.
Service migrations only ever add (expand, then contract in a later
release), so replicas of two versions can share the database during a
rolling deploy. Back up the database and, separately, the vault key: a
backup without the key cannot decrypt a single token.

Service migration 4 (roadmap S2b) adds a binding's generation and the
record of a WABA's moves: a database an earlier binary migrated is
migrated forward on the next `serve` or `migrate`, adding columns and a
table and rewriting nothing. The WABAs bound before it keep the routing
they had (an event of their binding's own second stays operator-only,
their undated events reach their tenant): the service does not know
whether another tenant held them. A WABA unbound by an earlier release
leaves no record, before the upgrade as during its rolling deploy: bound
afterwards to another tenant, it counts as a first onboarding, and its
previous holder's undated events that Meta still redelivers reach the
new holder (as they did before this release); a WABA moved wholly before
the upgrade keeps the earlier rules, with the same result. Do not move
WABAs between tenants in the 7 days and an hour before the deploy, nor
during it.

Service migration 7 (roadmap M2e) adds the media id an event records as
received (`wa_server_events.media_id`, no default: nothing is rewritten)
and builds its index, which reads the event outbox once and holds its
inserts until it is done: webhook deliveries wait meanwhile (or Meta
retries them). The outbox holds only `WA_SERVER_OUTBOX_RETENTION` of
events; a million cached rows took about half a second on Postgres 16.
Rows from before it record no media id: their media keep Meta's
`phone_number_id` check ("Media" below).

Service migration 8 (roadmap M2f) adds the identifiers each event names
its customers by (`wa_server_events.contacts`, no default: nothing is
rewritten) and builds its GIN index, which reads the outbox once and
holds its inserts meanwhile, as migration 7's does. Rows from before it
name nobody to an erasure: they go with the outbox's retention.

The inbox tables are kept forever unless `WA_SERVER_INBOX_RETENTION` is
set (housekeeping then purges what is older than it, roadmap M2a). The
event outbox keeps whole events (message texts, BSUIDs, phone numbers),
and since migration 8 the identifiers they name, for
`WA_SERVER_OUTBOX_RETENTION` (7 days by default). A customer is erased
on a number when you ask ("Erasing a customer" below); Postgres's own
copies (dead rows, WAL, replicas, backups, statement logs) are yours to
handle ([production.md § 8](../production/retention.md#8-retention-and-erasure-on-postgres)).

## Tenants and keys

A tenant is one of your merchants (or your own store). Its id is yours
(the CMS merchant id, say): 1 to 64 characters of `[A-Za-z0-9._:-]`,
immutable. Three kinds of API key, all `wak_<key id>_<secret>`, sent as
`Authorization: Bearer <key>`:

| Key | Acts as | For |
| --- | --- | --- |
| tenant key | its tenant | a backend that is one tenant (the store) |
| platform key | the tenant named in the `WA-Tenant` header, if among its allowed tenants (`*` or a list) | the CMS backend, acting for each merchant |
| admin key | nobody: `/v1/admin` only | operators |

Tenant and platform keys carry scopes (`numbers`, `send`, `media`,
`templates`, `flows`, `inbox`, `events`, `otp`, `signup`, `payments`,
`erasure`, `groups`, `calls`, `commerce`, `qr_codes`, `analytics`, `contacts` and
`routing` today; `webhooks` for the routes to come). `payments` (roadmap P2),
`erasure` (roadmap M2f), `flows` (roadmap M5d), `groups` (roadmap M5f), `calls`
(roadmap M5e), the four of roadmap M5g and `routing` (roadmap M5l) are new: a key minted before them does not carry them, so
mint one that does for those routes. `webhook_override` (roadmap M5c6) is not granted by `numbers` and no key holds it until you give it: it alone sets a number's webhook override ([Number settings](number-settings.md#number-settings)). `templates` does not grant `flows`: a
key that edits templates does not manage Flows. `inbox` does not grant
`erasure`: give the key that erases to the part of your backend that
handles privacy requests only. The service keeps only each key's id and the SHA-256 of its
secret, and shows the key once. Rotate by minting a new one, deploying
it, then revoking the old one: revocation and suspension take effect on
the next request, on every replica.

**1. The first admin key** comes from the CLI, never from the
environment:

```bash
ADMIN_KEY=$(DATABASE_URL=… meta-whatsapp-server admin create-admin-key --name ops)
```

**2. A tenant and its key**, through the admin API:

```bash
curl -sS -X POST http://127.0.0.1:8081/v1/admin/tenants \
  -H "Authorization: Bearer $ADMIN_KEY" -H "Content-Type: application/json" \
  -d '{"id": "merchant-42", "name": "Lucky Shrub"}'
curl -sS -X POST http://127.0.0.1:8081/v1/admin/tenants/merchant-42/keys \
  -H "Authorization: Bearer $ADMIN_KEY" -H "Content-Type: application/json" \
  -d '{"scopes": ["numbers"], "name": "medusa"}'
```

The second answer is `{"key": "wak_…", "api_key": {…}}`: store `key` in
your backend's secret manager now; it is not shown again. A platform key
for the CMS is `POST /v1/admin/platform-keys` with
`{"tenants": "*", "scopes": ["numbers"]}` (or a list of tenant ids).

**3. A WABA for the tenant.** Merchants will connect their own numbers
with Embedded Signup (M3). The platform's own WABA is attached by an
operator with a system user token that can reach it; the service asks
Meta for the WABA's numbers with that token, binds exactly those to the
tenant, stores the token encrypted and subscribes the app to the WABA's
webhooks. Keep the token out of your shell history and the process list:
pass the body from a file.

```bash
# attach.json: {"waba_id": "102290129340398", "token": "EAAG…"} (then delete it)
curl -sS -X POST http://127.0.0.1:8081/v1/admin/tenants/merchant-42/wabas \
  -H "Authorization: Bearer $ADMIN_KEY" -H "Content-Type: application/json" \
  -d @attach.json
```

A token Meta rejects while the numbers are listed is `422
invalid_request` on `token`, and nothing is bound or stored. Subscribing
the app comes last, once the WABA is bound and the token stored: if Meta
refuses it, the WABA stays attached and the call answers Meta's error
with `"step": "subscribe_app"` and `"resumable": true`; repeat it once
fixed. A token Meta rejects at that point is `409 reconnect_required`
(its numbers are marked so): repeat the attach with a valid token. An
attach during which another operator unbinds the WABA (and attaches it
again, to another tenant or the same one) answers `503
storage_unavailable` (retryable) and takes back the token it stored;
repeat it, and it answers for the WABA as it is then (refused, as
below, when another tenant holds it). A
WABA bound to one tenant is refused to another (`409
waba_owned_by_another_tenant`, decision D4, also for one of its
numbers); `GET /v1/admin/wabas/{waba_id}` says who holds it, and
`DELETE /v1/admin/wabas/{waba_id}/binding` frees it: the service
unsubscribes the app with the stored token if it still works (Meta
refusing does not stop it), then deletes the token and the bindings. That
is also the way to free a WABA whose token no longer works: its tenant
cannot disconnect it. Suspend a tenant with `PATCH
/v1/admin/tenants/{id}` and `{"status": "suspended"}`; delete it with
`DELETE /v1/admin/tenants/{id}`, which first disconnects each of its
WABAs from Meta and stops at the first that fails (`409` for one without
a usable token: unbind it first); its events go with it, and platform
keys listing it stop allowing it, for good (see
[Receiving Meta's webhooks](webhooks-in.md#receiving-metas-webhooks)). A tenant id
already taken is `409 tenant_exists`.

**One token, several tenants.** Nothing stops you attaching the same
system user token to WABAs of different tenants, and the service does
not ask Meta what else a token reaches when you attach it. Such a token
reaches every one of those WABAs, so what keeps one of those tenants out
of another's media and templates is only the service's check, on each
route taking an id, that the id is the path's number's or WABA's own
(see [Media](media.md#media) and [Templates](templates.md#templates)). Where you can,
attach a token that reaches that tenant's WABAs only.

**4. Rotating the vault key.** Put the new key in `WA_VAULT_KEY` (with a
new `WA_VAULT_KEY_ID`) and the old one in `WA_VAULT_PREVIOUS_KEYS`,
deploy, then call `POST /v1/admin/vault/rotate` (or run
`meta-whatsapp-server vault rotate`): it re-encrypts every bound WABA's
token under the new key, then every record the vault keeps past a
binding, and answers `{wabas, rotated, failed, records,
failed_records}`. Drop the old key once both `failed` and
`failed_records` are empty. The route is a request like any other, cut
at 55 s: a walk too large to finish in time answers `504 timeout` with
part of the tokens rotated. Repeating it is safe (tokens already under
the new key are only read), and the command has no deadline. Rotate at
least yearly, and at once on a suspected exposure
([production guide](../production/secrets.md#vault-key-cadence)).

Solution Partner onboarding keeps records past a WABA's binding: its
credit ledger outlives the token, and a business's revocation marker
outlives both. Since roadmap M3a the service remembers each such record
when it may be written (`wa_server_vault_records`: the WABA at its
onboarding's approval and its offboarding, the owner business with it),
and the rotation walks them besides the bindings (`records`; one that
fails is `failed_records`, as `waba/<id>` or `business/<id>`), so empty
lists again mean that nothing still needs the old key (the service
onboarded no Solution Partner merchant before M3a, so no earlier record
escapes the walk).

## A first call

With the tenant key (or the platform key and `WA-Tenant: merchant-42`):

```bash
curl -sS http://127.0.0.1:8081/v1/numbers -H "Authorization: Bearer $KEY"
curl -sS http://127.0.0.1:8081/v1/numbers/106540352242922 -H "Authorization: Bearer $KEY"
```

The first lists the tenant's numbers and their connection status from the
service's own records; the second asks Meta for the number's display
number, verified name, quality rating, name status and throughput, with
the WABA's token. Every call checks, in this order: the key (`401`), the
tenant (`403`), the scope (`403`), that the tenant owns the number or WABA
in the path (`404` otherwise, exactly as for a number that does not
exist), and only then reads the token. `GET`/`PATCH
/v1/numbers/{pn}/profile` reads and changes the business profile (its
picture too: [below](registration-and-profile.md#profile-picture-and-display-name)), and
`DELETE /v1/wabas/{waba_id}` disconnects a WABA: the service unsubscribes
the app with the WABA's token, and deletes the token and bindings only if
Meta agreed.
