# Parity: what it means and how to read it

Part of [Parity](../parity.md): what parity means, how the table is graded, and the
sources it was checked against.

## What parity means

The owner's definition (2026-09-26):

- **Cloud API only.** Every capability of Meta's Cloud API is a row.
  A Zaileys capability that works only over WhatsApp Web is listed and
  marked "n/a — unofficial protocol"; meta-whatsapp-rs has no WhatsApp
  Web provider and will not get one.
- **Zaileys' framework features are in scope**, although Zaileys runs
  them only over WhatsApp Web: commands, middleware, plugins, broadcast
  with rate limiting, scheduled messages, auto-delete, message stores,
  rich markdown responses, multiple accounts and typed errors. We build
  them on Cloud API webhooks.
- **Done** means every row that is not n/a is done in the library, and
  in the service wherever the service is meant to carry it
  ([roadmap.md § Done criteria](../roadmap.md#done-criteria-for-parity)).
- This is the comparison with Zaileys and Meta's Cloud API, not
  CONTRIBUTING.md's "docs and skills parity" (the docs and skills
  agreeing with the code).

## How to read the table

- **Status** is `library / service`, each one of done, partial, gap or
  n/a. A side is **done** when it carries every endpoint and field the
  capability's pages document for the Graph API version we target
  (v25.0), **partial** when it carries some, **gap** when it carries
  none, and **n/a** when that side does not carry the capability. A
  part another row covers counts in that row, and a part outside the
  Cloud API (Meta's ads APIs, say) is named and not counted.
  Something the service will carry counts as a gap (or partial) until
  it ships; the [roadmap](../roadmap.md) items that bring it are in
  parentheses. An n/a row says why instead.
- The same grades hold in [coverage.md](../coverage.md), whose
  **planned** is a gap here and whose **out of scope** is an n/a, and
  in [categories.md](../categories.md), which has no n/a (a category's
  n/a parts are named in its notes).
- **Zaileys (Web)** and **Zaileys (Cloud)**: Yes, No, Partial, or `—`
  when Zaileys does not mention the capability. The wording is ours.
- **Meta Cloud API**: doc paths relative to
  `https://developers.facebook.com/documentation/business-messaging/whatsapp/`
  (append `.md` for Markdown). **(nm)** marks one of the 5 pages Meta
  lists that the local mirror (`.meta-docs/`, `just meta-docs`) cannot
  fetch (`flows/changelog`, `overview`, `pricing/prepaid-billing`, `webhooks/reference/messaging-handovers`, `webhooks/reference/standby`: missing or gated at Meta); a
  claim resting on one rests on the reference pages or on our code's
  fixtures. Every other page cited is in the mirror.
- **Library** and **Service**: code cited by module path and symbol,
  never by line. `client::` is `meta_whatsapp_client::`, `webhooks::` is
  `meta_whatsapp_webhooks::`, `core::` is `meta_whatsapp_core::`,
  `adapters::` is `meta_whatsapp_adapters::`, `typst::` is
  `meta_whatsapp_typst::` (the facade `meta_whatsapp_rs` re-exports each
  under the same name), `inbox::` is `meta_whatsapp_rs::inbox::`,
  `server::` is `meta_whatsapp_server::`, the service's binary (its
  process: configuration, `serve`, the command line), `server_core::` is
  `meta_whatsapp_server_core::`, its framework-free core (the domain, the
  authorization order, event routing and polling, idempotency, the error
  model as data, and the ports its backends implement), and since roadmap
  S7 the crates the binary composes: `server_http::` is
  `meta_whatsapp_server_http::` (listeners, authentication, the error
  renderer, Meta's webhook, media, operations), `server_api_axum::` is
  `meta_whatsapp_server_api_axum::` (the `/v1` routes and their OpenAPI
  document), `server_store_memory::` and `server_store_postgres::` the
  backends; an item the service re-exports from another of its crates is
  cited where it is declared (the binary re-exports the moved modules
  under their old paths). The bot
  framework's items (`meta_whatsapp_bot::`, re-exported as
  `meta_whatsapp_rs::bot`) are cited by type (`Command::alias`) in a
  cell that names `meta-whatsapp-bot`. A type already qualified in a
  row is not qualified again in it. Routes are
  the service's `/v1` API; "the send union" is its message types
  (`server_api_axum::api::messages::MessageType`: text, the five media types,
  location, contacts, reaction, template, and interactive `button`,
  `list`, `cta_url`).
- Row numbers are permanent: other documents cite them.

## Sources

- **Zaileys** ([zeative/zaileys](https://github.com/zeative/zaileys), a
  Node library over two providers, Baileys for WhatsApp Web and Meta's
  Cloud API): its [feature matrix](https://zaileys.kejaa.id/feature-matrix)
  and the feature pages in its navigation (getting started, core
  concepts, messaging, bots, chats, groups, data, and its Cloud pages),
  read on 2026-09-26 through summaries. Where its pages disagree (its
  providers page against the matrix, for locations and HTML apps; the
  plugins and middleware pages against the matrix and the Cloud
  overview), the matrix and the Cloud overview win here. Not read: the
  quickstart, installation, client reference, changelog and the recipes
  other than auto-reply. The Zaileys columns were not re-read for this
  revision.
- **Meta**: `.meta-docs/`, crawled on 2026-09-24 and completed on
  2026-09-26. The rows that rested on the pages the first crawl missed
  were checked again against those pages that day: their key facts
  (limits, fields, endpoints) and every claim that something is absent,
  not each sentence. Rows 101 and 153 were rewritten on 2026-10-26
  against `templates/template-archival` and `templates/template-groups`
  as Meta served them that day, not against the mirror: the first now
  shows the archive and unarchive endpoints, and the second, absent
  from Meta's page list at the crawl, is in it now. Row 156 was checked
  on 2026-10-27 against
  `reference/whatsapp-business-phone-number/settings-api` and
  `reference/whatsapp-business-phone-number/whatsapp-business-account-phone-number-api`
  as Meta served them that day: both still document its fields by
  schema only, without an example.
- **Meta's Catalog API**, outside the WhatsApp docs and the mirror, for
  row 103: read on 2026-10-27 as Meta served it that day. From the
  Marketing API reference
  (`developers.facebook.com/documentation/ads-commerce/marketing-api/reference/`,
  as Markdown): `product-catalog`, `product-catalog/products`,
  `product-catalog/product_sets`, `product-set` and
  `product-set/products`. From the Graph API reference
  (`developers.facebook.com/docs/`, as HTML; the new documentation
  serves no product item page): `marketing-api/reference/product-item`,
  `graph-api/reference/whatsapp-business-account/product_catalogs` and
  `graph-api/results` (cursor pagination).
- **Meta's Flows pages**, for row 63: read on 2026-10-28 as Meta served
  them that day, as Markdown, not against the mirror:
  `flows/guides/flowjson`, `flows/guides/components`,
  `flows/guides/media_upload`, `flows/guides/versioning`,
  `flows/changelogs`, `flows/reference/error-codes`,
  `flows/guides/flowsapi` and `flows/guides/flows-templates`. The
  examples those pages show in an interactive preview are not in their
  Markdown and were not read.
- **Meta's webhook subscription pages**, for row 117: read on
  2026-11-01 as Meta served them that day, not against the mirror. As
  Markdown: `webhooks/overview` (§ Fields, the field names),
  `webhooks/create-webhook-endpoint` (the object
  `whatsapp_business_account`, the app token) and
  `solution-providers/manage-webhooks` (`GET /{WABA_ID}/subscribed_apps`
  and its example). As HTML, from the Graph API reference
  (`developers.facebook.com/docs/`, which serves no Markdown for them):
  `graph-api/reference/app/subscriptions` (`object`, `callback_url`,
  `fields` as `string[]`, `active`; reading needs the app token) and
  `graph-api/webhooks/subscriptions-edge` (its example answer gives each
  field as `{name, version}`; the doctor reads both shapes).
- **The Model Context Protocol**, for row 117's docs server, outside
  Meta's docs: the specification at `modelcontextprotocol.io`, read on
  2026-11-01 as Markdown. Revision 2026-07-28, the current one
  (`specification/versioning`): `changelog`, `basic/index` (`_meta`,
  `resultType`, the error codes), `basic/versioning` (no handshake, the
  dual-era rules), `basic/transports/stdio`, `server/discover`,
  `server/tools` (protocol errors against `isError`) and
  `server/utilities/caching`; and revision 2025-11-25's
  `basic/lifecycle` (the `initialize` handshake).
- **Us**: the code at b6fc893; for rows 17, 19 and 84–88, the bot
  framework's (B1).
