# Service: Templates

Part of [Run the service: meta-whatsapp-server](../server.md).

## Templates

With scope `templates`, on a WABA of the tenant:

| Route | Does |
| --- | --- |
| `GET /v1/wabas/{waba_id}/templates` | a page of `{id, name, language, status, category, components}`, `?status=`, `?name=`, `?limit=`, `?cursor=`; cached 60 s per WABA (Meta allows 200 management calls an hour per WABA) |
| `GET /v1/wabas/{waba_id}/templates/{id}` | one template of this WABA (2 to 6 management calls: its name, then the WABA's templates of that name, below) |
| `POST /v1/wabas/{waba_id}/templates` | create from Meta's JSON (`name`, `language`, `category`, `components`), checked locally first; `201 {id, status, category}`; takes an `Idempotency-Key` |
| `DELETE /v1/wabas/{waba_id}/templates?name=…[&id=…]` | every language of a name, or one (with an id, the WABA's templates of that name are listed first) |
| `POST /v1/wabas/{waba_id}/templates/authentication` | an authentication template in one or more languages (Meta's bulk management: each language created, or updated when it exists): `name`, `languages`, `otp_type` (`copy_code`, or `one_tap` with `supported_apps`), and optionally `add_security_recommendation`, `code_expiration_minutes` (keep it equal to the OTP settings' `ttl_seconds`) and `message_send_ttl_seconds`; `201 {data: [{id, status, language}]}`; takes an `Idempotency-Key`. `zero_tap` is refused (`422` on `otp_type`): creating one accepts Meta's zero-tap terms, which the service does not do for you (roadmap M3g) |

A definition breaking a documented limit is `422 invalid_request` with
`field`, before any request, and so is a key the service would not pass
on to Meta (a misspelling, or a field it does not know): never silently
dropped. The template definitions and sends of Meta's examples pass,
`body_text` as a flat list (`["Pablo", "860198"]`, the positional
parameters syntax) included, the payment templates among them (roadmap
P1c: the order details and payment request buttons, the order status
component, each checked by the library's payment rules; a payment button
of a currency or payment method the library has no rules for is `422
invalid_request` on its `parameters`, and an `order_details`,
`payment_request` or `order_status` object in a component or parameter
the library does not type, a `type` spelled `Button` for one, on that
component or parameter), but for shapes the library cannot carry yet,
refused on the key named:

- in a definition, `optimization_spec` (Marketing Messages API
  bidding), and `package_name` and `signature_hash` on a one-tap or zero-tap
  button itself, which Meta accepts on Graph API v20.0 and older only:
  write them in the button's `supported_apps`;
- a template as `GET` answers it, which is not a definition: its `id`,
  `status` or `correct_category`.

**Zero-tap is refused on both routes.** A zero-tap button's
`zero_tap_terms_accepted: true` accepts Meta's zero-tap terms, a legal
act the service does not take for a tenant: a definition holding it is
`422 invalid_request` on its path
(`components[2].buttons[0].zero_tap_terms_accepted`), and nothing
reaches Meta (it was passed through from M1b until M3c's review; `false`
is refused too, Meta would not create it). Who may accept them is the
owner's (roadmap M3g).

Meta refusing a definition is `422 template_rejected`, a WABA
at its limit `409 template_limit_reached`. Review results arrive as
`template_status_updated` events (`GET /v1/events`). A creation or deletion drops
the WABA's cached pages on the replica that made it; others may answer
the old list for up to 60 seconds.

**A template id is the WABA's.** Meta's template object does not say
which WABA it belongs to, so the service looks the id up among the
WABA's own templates: another WABA's template id, another tenant's
included, answers `404 not_found` like one that does not exist, and a
deletion by that id deletes nothing. A deletion is an `audit` event
with the public id of the key that asked it.

The lookup has limits to know about:

- It lists the WABA's templates with the list's `name=` filter, which
  Meta's reference for that list does not document (the service's tests
  cannot prove Meta honours it). If Meta ignored it, a template would
  be looked for among all the WABA's templates, as far as the pages
  below reach.
- It reads at most 5 pages of 100 templates (a name has one template
  per language, so one page is the rule): a template of the WABA beyond
  them answers `404 not_found`.
- Each lookup costs 2 to 6 of the WABA's 200 management calls an hour:
  `GET …/templates/{id}` asks for the id's name, then 1 to 5 pages; a
  deletion by id reads 1 to 5 pages, then deletes. Lists answered from
  the cache cost nothing, lookups are never cached.

### After the creation (roadmap M5b)

The same scope, the same WABA's token, each route one of the library's
calls:

| Route | Does |
| --- | --- |
| `PATCH /v1/wabas/{waba_id}/templates/{id}` | edit (`category`, `components`, which replaces all of them, `message_send_ttl_seconds`, …: Meta's `POST /{TEMPLATE_ID}` body); `204`. Only `APPROVED`, `REJECTED` or `PAUSED` templates; an approved one 10 times in 30 days, so the edit is never retried for you |
| `POST /v1/wabas/{waba_id}/templates/{id}/unpause` | unpause a template paused by its quality or by pacing; `204` |
| `GET /v1/wabas/{waba_id}/templates/{id}/compare?template_ids=…&start=…&end=…` | compare with another of the WABA's templates (one id, Meta's `template_ids`; each sent 1,000 times in the window): `{data: [{metric, type, …}]}` as Meta answers |
| `POST /v1/wabas/{waba_id}/templates/archive`, `…/unarchive` | `{"hsm_ids": [...]}`, 1 to 100; Meta's answer, its partial failures included (`failed_templates`: id → Meta's reason). An archived template is deleted 28 days later unless unarchived |
| `GET /v1/wabas/{waba_id}/templates/library` | the Template Library (`?search=`, `topic=`, `usecase=`, `industry=`, `language=`, `name=`): Meta's first page, `{data: [...]}` |
| `POST /v1/wabas/{waba_id}/templates/library` | create from a library entry (`name`, `language`, `category`, `library_template_name`, `library_template_button_inputs` as an **array of objects**, not the page's quoted string); `201 {id, status, category}`; takes an `Idempotency-Key` |
| `POST /v1/wabas/{waba_id}/templates/migrations` | `{source_waba_id, page_number?, count?, template_ids?}`: recreate another of **your tenant's** WABAs' templates here (Meta's rule: the same business; `APPROVED` and `GREEN` or `UNKNOWN` quality only); `{migrated_templates, failed_templates}`; takes an `Idempotency-Key` |
| `POST /v1/wabas/{waba_id}/template-groups` | create a group (`name`, `description`, `whatsapp_business_templates`: ids as strings or Meta's integers); `201 {id}`; takes an `Idempotency-Key` |
| `GET`, `PATCH`, `DELETE /v1/wabas/{waba_id}/template-groups/{group_id}` | read it (with the first page of its templates), change it (`name`, `description`, `add_templates`, `remove_templates`), delete it (its templates stay) |

What the service checks before Meta is asked, each refusal sending
nothing:

- **Every template id is the WABA's.** One id (an edit, an unpause,
  both of a comparison) is looked up by its name, as a get is. A list
  (an archive, an unarchive, a group's templates, a migration's) is
  found in one walk of the WABA's templates, 100 a page and **at most
  10 pages**: a WABA with more than 1,000 templates cannot act on those
  past them here (design D116). An unarchive walks the archived ones.
  An id not found is `404 not_found`, nothing done.
- **A migration's source is one of your tenant's WABAs**, else `404`
  before its token is read; its `template_ids` are found with its own
  token, the migration posted with the destination's (design D117).
- **A group is the WABA's**: read first, acted on only when Meta names
  the path's WABA as its owner (design D118); a list of a WABA's groups,
  and the pages after the first of a group's templates, are not offered
  (no page of Meta's documents them).
- Bodies are Meta's JSON, a key the service would not pass on refused on
  its path, and a `zero_tap_terms_accepted: true` anywhere (an edit's
  buttons, a library button input) refused as on a creation.

Each change that succeeded is an `audit` event (`template_edited`,
`template_unpaused`, `templates_archived`, `templates_unarchived`,
`templates_migrated`, `template_group_updated`,
`template_group_deleted`). Archiving, unarchiving, migrating and editing
drop the WABA's cached pages on the replica that made them.
