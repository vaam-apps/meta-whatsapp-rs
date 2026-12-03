# Service: Payments and commerce

Part of [Run the service: meta-whatsapp-server](../server.md).

## Payments

India's WhatsApp Payments and Brazil's payment messages (roadmap P2;
Meta's `payments/payments-in/*` and `payments/payments-br/*` pages).

- **The messages** are sends, scope `send`: `interactive` of type
  `order_details` (an order to review and pay, `action.name`
  `review_and_pay`) or `order_status` (its new status, `review_order`),
  with `action.parameters` exactly as Meta's pages write them (a UPI
  intent link, a payment link, a payment gateway's configuration in
  India; a Pix code, a payment link, a Boleto or a one-click card in
  Brazil). The library reads them, nothing dropped (a key it does not
  know is `422` on its path), and checks every rule of the order's
  currency, `INR` India's and `BRL` Brazil's (the total equation, the
  offsets, the `reference_id`'s alphabet and length, …), before the
  request. An `order_status` names no currency on the wire, so it is
  checked by Brazil's rules, the wider: an India order's `pending`
  status or `payment` update is Meta's to refuse. The header of an
  `order_details` is an image (`id` or `https://` `link`); the image's
  `provider` some examples print is in no table and refused. The order
  templates and Brazil's payment request button go through `type`
  `template`, as before.
- **The routes**, scope `payments`, India's alone (Brazil documents no
  configuration and no lookup: its payments are your bank's or PSP's):

| Route | Does |
| --- | --- |
| `GET /v1/wabas/{waba_id}/payment-configurations` | the WABA's payment configurations |
| `POST /v1/wabas/{waba_id}/payment-configurations` | create one (Meta's body: `configuration_name`, `provider_name` among `upi_vpa`, `razorpay`, `payu`, `zaakpay`, `merchant_category_code`, `purpose_code`, `merchant_vpa`, `redirect_url`); `201` with the gateway's OAuth link |
| `GET`, `DELETE /v1/wabas/{waba_id}/payment-configurations/{configuration_name}` | one; remove it (send no order naming it first) |
| `POST /v1/wabas/{waba_id}/payment-configurations/{configuration_name}/oauth-link` | a new OAuth link (`{"redirect_url": …}`, optional) |
| `GET /v1/numbers/{pn}/payments/{configuration_name}/{reference_id}` | an order's payment, its attempts and refunds |
| `POST /v1/numbers/{pn}/payments/refunds` | refund an order (Meta's body: `reference_id`, `speed`, `payment_config_id`, `amount` with `currency` `INR`, `value` and `offset`, as strings or numbers) |

- **Times** are RFC 3339 strings under Meta's names
  (`created_timestamp`, `expiration`), as every time of the service.
- **The OAuth link is a credential**: it links whatever gateway account
  opens it. Give it to the merchant only; its answers carry
  `Cache-Control: no-store`. A creation and a new link take
  an `Idempotency-Key`, and the answer the service keeps for a repeat has
  no `oauth_url` (`null`): the records never store the link; ask for a
  new one.
- **A refund is never made twice**: it requires an `Idempotency-Key`
  (without one, `428 idempotency_key_required`, nothing asked of Meta:
  design D56), the library never replays it after a timeout, and a `504` says
  `may_have_been_sent: true`. Look the payment up (its `refunds`) or
  repeat with the same key; never refund again under a new key. The
  amount is not compared with what was paid. A refund, a creation, a
  removal and a new link are audit events naming the key and the
  configuration; a refund's also names the number, the order's
  `reference_id`, the amount and Meta's refund id, and one cut by a
  timeout is audited with the `outcome` `unknown` (design D58).
- **The configuration a lookup or a refund names is looked for in the
  number's own WABA first** (one request more): a name it has none of is
  `404 not_found`, and the payment is neither read nor refunded (as is
  an answer naming another configuration; when Meta fails on that
  check, the answer says `may_have_been_sent: false`, and a refund's key
  is free to repeat). A configuration's name is
  one path segment: one holding `/` or `\` is `422 invalid_request`
  before any request (design D51). Meta asks you to read the payment
  here rather than trust the webhook alone.
- **Webhooks**: `payment_configuration_updated` events (a configuration's
  status), India's payment status in `status_updated` events
  (`data.status.type` `payment`, with `data.status.payment`), Brazil's
  `payment_method` reply in `message_received` events.
- **Meta's terms**: until the WABA accepted the WhatsApp Payments terms
  of service, Meta refuses (`403 permission`, `131005`; a send
  `403 payment`, `134011`), and `error.graph.details` carries Meta's
  link, which the merchant opens. No route of the service accepts them.
- India's checkout button templates (a template whose `order_details`
  button carries `shipping_info`) and the alpha third-party validation
  (a `razorpay` or `payu` payment setting with its
  `encrypted_payment_gateway_data`) go through the same send (roadmap
  P1d). Not yet (roadmap P2b): linking a configuration's data endpoint.

## Commerce, QR codes, analytics and the block list

Four scopes, one per family (roadmap M5g, design D140; the names are
**pending the owner's confirmation before the first release**):
`commerce`, `qr_codes`, `analytics` and `contacts`. A key minted before
M5g carries none of them, and `send` grants none: blocking acts on a
person and a QR code is public, so mint a key for these routes on
purpose. Each route is one of the library's calls, made with the WABA's
token.

| Scope | Route | Does |
| --- | --- | --- |
| `commerce` | `GET`, `PATCH /v1/numbers/{pn}/commerce-settings` | the cart and the catalog's visibility; the change takes `is_cart_enabled` and/or `is_catalog_visible` (at least one), `204` |
| `commerce` | `GET /v1/wabas/{waba_id}/catalogs`, `…/catalogs/{catalog_id}`, `…/catalogs/{catalog_id}/products` | the catalog the WABA connects, and its products, a page of 1 to 100 (`limit`, `cursor`, `return_only_approved_products`, and `filter`: Meta's product set filter rules as JSON text, e.g. `{"product_type": {"i_contains": "shirt"}}`, parsed and bounded first, `422` on `filter` otherwise) |
| `commerce` | `GET /v1/wabas/{waba_id}/catalogs/{catalog_id}/product-sets`, `…/product-sets/{set_id}`, `…/products/{product_id}` | a catalog's product sets (a page of 1 to 100), one set and one product; a set or a product of another catalog is `404`, with only the checks sent (D281) |
| `qr_codes` | `POST`, `GET /v1/numbers/{pn}/qr-codes` | create (`prefilled_message`, 1 to 140 characters; `generate_qr_image`, `PNG` or `SVG`; takes an `Idempotency-Key`), `201`; list, a page of 1 to 25 |
| `qr_codes` | `GET`, `PATCH`, `DELETE /v1/numbers/{pn}/qr-codes/{code}` | read, change the message, delete (`204`, audited as `qr_code_deleted`) |
| `analytics` | `GET /v1/wabas/{waba_id}/analytics/template-groups` | per template group, daily: `start`, `end` (as template analytics, 90 days), `group_ids` (1 to 10, each read first and found to be the WABA's: another's is `404`, the analytics not asked for), `metric_types` (lowercase) |
| `analytics` | `POST /v1/wabas/{waba_id}/analytics/template-insights` | confirms template insights, `204`, under an `Idempotency-Key`, audited. **A legal act**: Meta's page says it directs Meta to add link tracking and to collect and anonymize chat data and cannot be undone, so it is `403 feature_not_available`, nothing asked of Meta, until `WA_SERVER_LEGAL_ACTS=on` |
| `analytics` | `PUT /v1/wabas/{waba_id}/analytics/templates/{template_id}/click-tracking` | `{"opted_out": true}` turns button click tracking off for one of the WABA's templates (`false`: back on); the service sends the template's current category, `204`, under an `Idempotency-Key`, audited; no text of Meta's in any answer |
| `analytics` | `GET /v1/wabas/{waba_id}/analytics/messaging`, `…/conversations`, `…/pricing`, `…/templates` | the four analytics: `start` and `end` (RFC 3339; template analytics also take `YYYY-MM-DD` days), `granularity`, the filters as comma-separated lists |
| `contacts` | `GET`, `POST /v1/numbers/{pn}/blocked-users`, `POST …/blocked-users/unblock` | the block list (a page of 1 to 100); block or unblock 1 to 1,000 people, `{"users": [{"phone": "+1650…", "user_id": "US.…"}]}` (a phone with its `+`, a BSUID, or both); both take an `Idempotency-Key` |

What the service checks before Meta is asked, each refusal sending nothing
(or, for the two lookups, only the lookup):

- **A catalog is the WABA's** (D141): it must be among the WABA's own
  `product_catalogs` (one read), else `404 not_found`, and its products
  are never asked for. Only the first page of that list is read.
- **A QR code is the number's** (D144): the code is looked for in the
  number's own list first (`GET /{pn}/message_qrdls?code=…`) and read,
  changed or deleted only when that list holds it; another number's code,
  or none, is `404 not_found`. **This costs one more request to Meta**
  per read, change or deletion, and nothing is changed by a refusal.
  Another tenant's number is refused with no request at all.
- **Template analytics name the WABA's own templates** (D145, with the
  walk of D116): 1 to 10 `template_ids`, each among the WABA's templates,
  else `404 not_found` and the analytics are not asked for.
- **Ranges and filters are bounded** (D145): `start` at most a year before
  now (90 days for templates), `end` after `start`, a range of at most a
  year (90 days for templates), a `HALF_HOUR` range of at most 31 days (the
  service's bound: the answer holds a data point per half hour and
  dimension); a list filter holds at most 50 values, each one of Meta's
  documented values, a `phone_numbers` entry only digits (they are written
  into a field expansion) and a `country_codes` entry two letters.
- **Pages are bounded** (D142): `limit` 1 to 100 on products and the block
  list, 1 to 25 on QR codes. A `cursor` is the opaque `next_cursor` of the
  previous page; it only moves within the list the path names.
- A block names people by phone number **with its `+`** or by BSUID (a
  parent BSUID and a group are refused, `422`). Meta only blocks a person
  who wrote to the number in the last 24 hours.

A block or an unblock answers `200` even when Meta refused some people:
`{done, refused, error_code}`, each refusal carrying Meta's error code
and the service's kind for it (`reasons: [{code, kind}]`), **never Meta's
text**, which may quote the person. Neither a failed block nor a failed QR
creation or change carries or logs Meta's texts, for the same reason. A
block, an unblock and a deletion of a QR code are audit events
(`users_blocked`, `users_unblocked`, `qr_code_deleted`): the blocks by how
many people they named, blocked and Meta refused, **never by who**; a
timeout, or Meta's `139100` with an error status (some were not changed,
not which), is an `unknown` outcome.

Not routed (roadmap M5g2): a catalog's product sets, one product by its
id, the products edge's `filter`, template group analytics, and the two
analytics switches (template insights, button click tracking). Call
analytics wait for the calling routes (M5e); a group's analytics are the
groups' (above).
