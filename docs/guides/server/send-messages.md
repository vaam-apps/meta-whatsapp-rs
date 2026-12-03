# Service: Send messages

Part of [Run the service: meta-whatsapp-server](../server.md).

## Send messages

`POST /v1/numbers/{pn}/messages` (scope `send`) takes Meta's message
object under the service's envelope: `to`, `type`, the object `type`
names, and optionally `reply_to` (a received message's id) and
`callback_data` (echoed in the message's status events as
`data.status.biz_opaque_callback_data`, Meta's name for it):

```bash
curl -sS -X POST http://127.0.0.1:8081/v1/numbers/106540352242922/messages \
  -H "Authorization: Bearer $KEY" -H "Content-Type: application/json" \
  -H "Idempotency-Key: order:1234:shipped" \
  -d '{"to": {"phone": "+16505551234"}, "type": "text",
       "text": {"body": "Your order 1234 has shipped."}, "callback_data": "order:1234:shipped"}'
```

It answers `202 {"message_id": "wamid.…", "contacts": [...]}`: Meta
accepted the message; delivery arrives later as `status_updated` events
(`GET /v1/events`), whose `data.status.id` is that `message_id` and
`data.status.status` the new state (`sent`, `delivered`, `read`,
`played`, `failed`). After a `504`, which gives you no `message_id`, look for your
`callback_data` in `data.status.biz_opaque_callback_data` before
concluding the message never went out.

- **Recipients**: `{"phone": "+16505551234"}` in E.164 **with** its `+`
  (a number without it is refused, `422` on `to.phone`, before any
  request: Meta would read it as local to the sending number's country),
  `{"user_id": "US.13491208655302741918"}` (the business-scoped user id a
  webhook carries), both (Meta uses the phone number), or
  `{"group_id": "…"}`.
- **Types**: `text`; `image`, `video`, `audio`, `document`, `sticker` by
  uploaded `id` or `https://` `link` (Meta fetches it, the service never
  does); `location`, `contacts`, `reaction`; `template` (Meta's object:
  `name`, `language`, `components`); `interactive` of type `button`,
  `list` or `cta_url`, or the payment messages `order_details` and
  `order_status` ([Payments](payments-and-commerce.md#payments)); since roadmap M5a also `pin`
  (to a group: `pin` with `expiration_days`, 1 to 30, or `unpin`), and
  the `interactive` types `location_request_message`,
  `request_contact_info`, `call_permission_request` (its body only),
  `voice_call`, `flow`, `address_message` (India), `carousel` (2 to 10
  media cards, an image or video `link` each, or product cards),
  `product`, `product_list` and `catalog_message`. Each is written as
  Meta's page for it writes it, `card_index` and every `action.name`
  included. Anything else is `422 unsupported_message_type`. Every limit
  Meta documents is checked before the request (`422 invalid_request`
  with `field`), and so is every key: one the service would not pass on
  to Meta (a footer on a carousel, a misspelt Flow parameter, a card's
  media by `id`) is `422` on its path, never dropped.
- **Direct Send** (`direct-send`, for the accounts Meta made eligible):
  `category` (`utility`, `authentication` or `service`; any other is
  `422` on `body`), `ttl_seconds` and `direct_send_config:
  {template_name}` ride on any type, checked by the library's rules
  before the request: a TTL only with `utility` (30 to 43,200 seconds)
  or `authentication` (30 to 900), a business-named template with
  `utility` only (lowercase letters, digits and `_`), no
  `authentication` message to a `user_id` alone (`422` on `to`), and
  the tighter limits (1,024 characters of text, 60 of a header). Which
  formats Direct Send takes is Meta's to answer (its supported features
  page), as is an account's eligibility (`100`).
- **Objects named by id**: a Flow's `flow_id`, a product message's `catalog_id` and
  (since M5b) every `catalog_id` a template's product parameters carry
  are checked first to be the number's WABA's, with the
  number's token (`GET /{flow_id}`, `GET /{waba_id}/product_catalogs`);
  another WABA's, or an id Meta refuses, is `404 not_found` and nothing
  is sent (a failed check: `may_have_been_sent: false`). A Flow's
  `flow_name` is Meta's to find in the number's WABA. The `flow_token`
  is never logged.
- Meta enforces the 24-hour window: a free-form message outside it is
  `409 customer_service_window_closed` (send a template). Every type
  above is free-form but `template` and a Direct Send `utility` or
  `authentication` message, which Meta sends as a template; a call
  permission request, a call button, a Flow or a catalog outside the
  window goes as a template with that button instead.
- **The Messaging Account billed** (roadmap M5c5, design D37): since
  Meta's account model evolution a number can belong to several
  Messaging Accounts, and a send whose access token reaches more than
  one names the one billed as `messaging_account_id` (Meta requires it
  then from its phase 2, H1 2027). The service names the number's
  binding's WABA id (a WABA id is its Messaging Account's) on every send
  from the number: this route and an [inbox](inbox.md#the-inbox) reply, whatever
  the type (`WA_SERVER_SEND_MESSAGING_ACCOUNT_ID`, on; `off` sends
  none and Meta resolves the account from the token). Your body cannot
  choose it: `messaging_account_id` (or Meta's deprecated alias
  `paid_messaging_account_id`) in a send or a reply is `422
  invalid_request` on `body`, nothing sent. The OTP issue (`POST /v1/otp/issue`)
  names it too, the sending number's binding's, and so do the
  [calling](calling.md#calling) actions (roadmap L29, design D310). Not named: the
  marketing send (Meta documents the field on `/messages` only).
- **A number shared by several Messaging Accounts** is held by one
  binding. Attaching a WABA that lists a number your tenant already
  holds under another WABA moves the number to the new binding, so
  the latest same-tenant attach is the account billed from then on (and
  the token its sends use); another tenant's attach of the number is
  `409 waba_owned_by_another_tenant`, and changes nothing. Templates
  belong to the Messaging Account they were created in: after the move
  the number's template sends find only the new account's templates, so
  create them there or migrate them
  (`POST /v1/wabas/{waba_id}/templates/migrations`; Meta resets a
  migrated template's quality rating). Two bindings for one number (each
  Messaging Account kept, keyed by WABA and number) is the owner's
  decision (`OPEN_QUESTIONS.md` #46), not offered.
- `POST /v1/numbers/{pn}/messages/{message_id}/read` shows the blue ticks
  on a received message; `{"typing_indicator": true}` shows "typing…" too,
  only when you are about to reply.

### Idempotency keys

Sends, uploads, template creation and a display name's request take an `Idempotency-Key` header (1
to 255 visible ASCII characters), scoped to the tenant. Derive it from
your own records (`order:1234:shipped`) and set `callback_data` to the
same. With one:

- the same key and request never reach Meta twice: a repeat gets the
  first answer back, byte for byte, with `Idempotent-Replayed: true`,
  including a `504 timeout` (the message may have gone out: reconcile
  through its status events, never with a new key);
- an answer that proves nothing was sent (`may_have_been_sent: false`: a
  validation refusal, a 4xx from Meta such as `409
  customer_service_window_closed`, throttling) **releases** the key, so
  you may repeat the request with it once the cause is fixed;
- the same key with another request is `422 idempotency_key_reused`; a
  repeat while the first still runs `409 idempotency_in_progress`; a
  repeat after the first died mid-way (its lease, twice the Graph
  timeout, ran out) `409 outcome_unknown`, `may_have_been_sent: true`,
  never a new send.

Answers are kept `WA_SERVER_IDEMPOTENCY_TTL` (24 hours), then the key is
free again.

What "the same request" means: the operation and what it acts on, never
how its path is spelled. A key covers the operation (a send, an upload,
a template creation), the number or WABA its path names, read as an id
(`/v1/numbers/106540352242922/messages` and the same path with the
digits percent-encoded are one request), and the body: a JSON body as
JSON (key order and whitespace do not count; `1` and `1.0` are two
bodies), an upload as its type, its file name as the service sends it to
Meta (cleaned: `résumé.pdf` goes as `r_sum_.pdf`) and its file. The same key and body on another of your numbers,
or for another operation, is `422 idempotency_key_reused`.

> **Changed before the first release** (roadmap S6, design D27): before
> it, a key covered the request's method, its path as sent and its
> body. **Keys claimed before the upgrade keep replaying:** a repeat of
> the same request, spelled as it was then (the same path, the same
> body), still gets the kept answer, for as long as the record lives
> (`WA_SERVER_IDEMPOTENCY_TTL` after the first request, 24 hours by
> default), because the service also matches the fingerprint of then;
> with another body it is `422 idempotency_key_reused`, as before. Two
> limits of that window: a repeat of an old key under another spelling of
> its path (percent-encoded digits) is `422`, as it was before the
> upgrade; and during a rolling deploy, a key claimed by an upgraded
> replica and repeated on one not yet upgraded is `422` there (the old
> release knows only the old fingerprint), never a second send. Treat a
> `422 idempotency_key_reused` on a key you reused on purpose as "this
> key was used": reconcile the first request through its status events,
> and do not resend it under a new key unless you know it never went out.
