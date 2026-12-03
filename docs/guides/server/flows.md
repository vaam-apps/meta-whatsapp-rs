# Service: Flows

Part of [Run the service: meta-whatsapp-server](../server.md).

## Flows

WhatsApp Flows' management and their data endpoint (roadmap M5d; Meta's
`flows/guides/flowsapi`, `flows/guides/lifecycle` and
`flows/guides/implementingyourflowendpoint`). Sending a Flow is a message
(`interactive` of type `flow`, or a template's Flow button: [Send
messages](send-messages.md#send-messages)).

**Managing a WABA's Flows** takes a key with the scope `flows` (not
`templates`):

| Route | What |
| --- | --- |
| `POST /v1/wabas/{waba_id}/flows` | create a Flow: `{name, categories, clone_flow_id?, endpoint_uri?, flow_json?, publish?}` → `201 {id, validation_errors}`. `flow_json` is the Flow JSON, the object itself or Meta's text. Takes an `Idempotency-Key` |
| `GET /v1/wabas/{waba_id}/flows?cursor=` | the WABA's Flows (Meta takes no page size: `limit` is `422`) |
| `GET`, `PATCH`, `DELETE /v1/wabas/{waba_id}/flows/{flow_id}` | read; change `name`, `categories`, `endpoint_uri`; delete (drafts only) |
| `PUT /v1/wabas/{waba_id}/flows/{flow_id}/json` | replace the Flow JSON: the body is the Flow JSON itself (an object, at most 2 MiB), sent to Meta as it arrived, so the lines of its validation errors are your text's → `{success, validation_errors}` |
| `POST /v1/wabas/{waba_id}/flows/{flow_id}/preview` | `{invalidate?}` → `{preview_url, expires_at}`: the link opens the Flow without a login, for 30 days; treat it as a secret |
| `POST …/flows/{flow_id}/publish`, `…/deprecate` | publish (a published Flow can no longer be deleted, only deprecated), deprecate (terminal) |

- **A Flow id is the WABA's, or it does not exist.** A Flow is read first
  (`GET /{flow_id}`) and acted on only when Meta names the path's WABA as
  its owner (also for a `clone_flow_id`): another WABA's Flow, an id
  Meta refuses, or an id that is not a Flow is `404 not_found`, and that
  read is the only request made (design D135).
- **Meta validates the Flow JSON.** A creation or an upload with errors
  is stored all the same and answers `validation_errors` as Meta wrote
  them; publishing is refused (`422 invalid_parameter`, with Meta's
  `details`) while any is left or a publishing check fails
  (`flows/guides/healthmonitoring`: a number with a business public key,
  the endpoint set and healthy, a connected Meta app).
- **Connecting a Meta app** to a Flow with an endpoint is
  `application_id` (digits) on the `PATCH`. **Not offered yet**: a
  Flow's `health_status` and its assets (the library has both).
- Each change that succeeded is an `audit` event (`flow_updated`,
  `flow_json_uploaded`, `flow_published`, `flow_deprecated`,
  `flow_deleted`; never a Flow's JSON); the rate class is `templates`.
- **A Flow cannot point at another WABA's data endpoint.** A creation
  or a change whose `endpoint_uri` is this service's address for Flows
  (`…/webhooks/flows/<id>`) with another WABA's id is `422
  invalid_request` on `endpoint_uri`; any other `https` URL is yours.

**A Flow key per tenant** (roadmap M5d2). Each tenant sets the private key
its WABA's Flow requests are decrypted with, so that no tenant's traffic is
decrypted with a key another tenant, or the deployment, can use:

```sh
curl -X PUT "$API/v1/wabas/$WABA_ID/flow-key" -H "Authorization: Bearer $KEY" \
  -H "Idempotency-Key: flow-key-1" -H "Content-Type: application/json" \
  -d "$(jq -n --rawfile k private.pem '{private_key: $k}')"
```

The answer is the key's **public** half (set it as the business public key
of each number the Flow is sent from) and its SHA-256; the private key is
stored sealed in the token vault and never answered, logged or audited
(`GET` reads the public half again, `DELETE` removes the key; scope
`flows`; audited as `flow_key_set` and `flow_key_deleted`). The key must be
an unencrypted 2048-bit RSA key in PEM, else `422 invalid_request` on
`private_key`. The service uses the tenant's own key first; a request that
key cannot decrypt is `421`, never retried with another. Without one, the
deployment's key serves only if `WA_SERVER_FLOWS_DEPLOYMENT_KEY_FALLBACK`
is `allow`, else `404`. Replacing the key has no overlap: requests
encrypted to the old public key are `421` until each number's public key is
updated at Meta. Disconnecting the WABA deletes its key.

**A number's business public key** (roadmap M5d2). Each number a Flow is
sent from needs the public half of the Flow key set at Meta:

```sh
curl -X PUT "$API/v1/numbers/$PN/business-public-key" -H "Authorization: Bearer $KEY" \
  -H "Content-Type: application/json" \
  -d "$(jq -n --rawfile k public.pem '{business_public_key: $k}')"
# {"public_key_sha256": "…", "matches_flow_key": true}
```

The key must be one `PUBLIC KEY` PEM block holding a 2048-bit RSA key,
else `422 invalid_request` on `business_public_key` (a private key is
refused and never quoted), and nothing is sent to Meta. If you set a Flow
key for the number's WABA, the key must be that key's public half, else
`422` on `flow_key`: every Flow of the number would be encrypted to a key
the data endpoint cannot open. If your own endpoint holds another key,
send `"allow_flow_key_mismatch": true`. `GET` reads what Meta holds, its
signature status (`VALID`, `MISMATCH`: upload the key again) and whether
it is the Flow key's public half. Scope `flows`; audited as
`business_public_key_set` with the key's SHA-256, never the key, and
`flow_key_override: true` when `allow_flow_key_mismatch` let a key through
that is not the Flow key's public half.

**Files users upload** (roadmap M5d2). A Flow with a `PhotoPicker` or
`DocumentPicker` sends your endpoint, for each file, an object with a
`cdn_url` and `encryption_metadata`. Post that object to get the file,
downloaded, verified and decrypted:

```sh
curl -X POST "$API/v1/wabas/$WABA_ID/flow-media" -H "Authorization: Bearer $KEY" \
  -H "Content-Type: application/json" -d "$MEDIA_OBJECT" -o photo.jpg
```

The answer is the file's bytes (`application/octet-stream`, an
`attachment`), and only when the file's SHA-256, its HMAC and the
decrypted file's SHA-256 all matched (`502 integrity` otherwise, with
nothing in the body). Treat the bytes as untrusted input: Meta warns that a
file may be malicious. The service fetches only an `https` URL of a host
**name** in `WA_SERVER_FLOWS_MEDIA_HOSTS` (default `*.whatsapp.net`) that
resolves to public addresses, follows no redirect and sends no credential;
anything else is `422` on `cdn_url` with nothing fetched. At most 25 MiB
(`413 media_too_large`), four at once per replica (`429`), 60 seconds
(`502 media_download_failed`, retryable). The URL, the keys and the bytes
are in no log or audit event.

**The data endpoint.** A Flow with an endpoint is called by Meta at its
`endpoint_uri` on every screen that exchanges data. Either host your own
endpoint and set its URL, or let the service decrypt and answer for
you: set your Flow key (above, or `WA_SERVER_FLOWS_PRIVATE_KEY` for the
deployment), give the Flow
`https://<your public host>/webhooks/flows/{waba_id}` as its
`endpoint_uri`, and set the key's **public half** as the business public
key of the number the Flow is sent from (Meta signs it on upload;
`PUT /v1/numbers/{pn}/business-public-key`, below):

```sh
openssl genrsa -out private.pem 2048          # no -des3: no password
openssl rsa -in private.pem -pubout -out public.pem
```

(A key made with Meta's `-des3` command: `openssl pkcs8 -topk8 -nocrypt
-in private.pem -out private_unencrypted_pkcs8.pem`.) The route is on the
**public listener**, with no API key: Meta's `X-Hub-Signature-256`,
checked with the app secret (`WA_APP_SECRET`, and the previous one while
rotating), is its authentication, before anything else is read. It
answers the health check (`ping`) and an error notification itself; a
data exchange is decided by the integrating app, a `FlowHandler` the
embedder plugs in (design D134). **The binary plugs in none, so every
data exchange answers `503` until an embedder supplies a handler**: embed
the service with a `FlowHandler` (a callback URL the service calls is
planned, roadmap M5d2), so use the
service's endpoint with the binary only for a Flow whose health check
matters, or host your own endpoint. Statuses: `432` bad signature, `421`
cannot decrypt (Meta's client then downloads the public key again), `404`
no key, an unbound WABA or a suspended tenant, `503` the app unavailable
or slower than 5 s, `500` it failed, `413` over 256 KiB. Nothing of a
request's data, token or sealed text is logged;
`wa_server_flow_endpoint_requests_total{outcome}` counts the answers.
The request carries no Flow id, so a handler tells Flows apart by the
`flow_token` it put in the message (check it: it is the session). A
replayed signed request is answered again (Meta states no validity window
for a request; design D136).

**Check the `flow_token` against the tenant.** The `422` above stops
a Flow made *through the service* from naming another WABA's data
endpoint, but a merchant who manages a Flow on Meta directly (Flow
Builder, or the Graph API with its own token) can still point it at
`…/webhooks/flows/<another WABA>`. The signature names the app, not the
WABA, and with one deployment key (D133) the request decrypts either
way. So a handler must treat the WABA in the path as a routing hint
only: accept a data exchange only when its `flow_token` is one the app
itself issued for that WABA's tenant, and answer an unknown token with
an error screen. A key per tenant (roadmap M5d2) closes this in the
service.
