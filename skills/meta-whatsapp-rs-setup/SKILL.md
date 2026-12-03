---
name: meta-whatsapp-rs-setup
description: "Setting up meta-whatsapp-rs for WhatsApp - what to create on Meta's side first (app, WABA, phone number id, system user token, app secret, verify token), building the Client with meta_whatsapp_rs::client, meta_whatsapp_rs::client_builder or Client::builder (transport, timeout, retry policy, API version pinning, proxy endpoint), per-merchant clients with with_token, and calling a Graph endpoint meta-whatsapp-rs does not wrap without leaking the token. Load when creating the WhatsApp client, wiring tokens and configuration, upgrading the Graph API version, or calling an unwrapped endpoint."
---

# meta-whatsapp-rs-setup

> **Verified against meta-whatsapp-rs df598e6647242d4f471579d7f84df12c3032c651 (2026-10-27).** On another revision, trust the code over this page.

Reference code: [examples/client.rs](examples/client.rs), compiled and
tested by meta-whatsapp-rs's own gate.

## When to use

Before the first message: the Meta-side checklist, then one `Client` per
process. Also when tuning timeouts and retries, pinning the Graph API
version, or reaching an edge meta-whatsapp-rs does not wrap.

## On Meta's side, once

| # | Step | You end up with |
| --- | --- | --- |
| 1 | App Dashboard: an app with the **Connect with customers through WhatsApp** use case, in a business portfolio | app id |
| 2 | The use case's API Setup: connect or create a WhatsApp Business Account | WABA id, phone number **id** |
| 3 | Business Settings → System users: a system user with your app and WABA assigned; a token with `whatsapp_business_messaging` and `whatsapp_business_management` | a long-lived system user token |
| 4 | App settings → Basic | the app secret (server only) |
| 5 | A random verify token; your webhook endpoint deployed; callback URL and fields set in the use case's Configuration | webhooks arriving (`meta-whatsapp-rs-webhook-endpoint`) |
| 6 | Business verification, a payment method in WhatsApp Manager | production limits |

The token the API Setup page shows is a user token that expires within
hours: tests only. A merchant's own number goes through Embedded Signup
instead (`meta-whatsapp-rs-embedded-signup`). Meta's pages are the authority:
[get-started](https://developers.facebook.com/documentation/business-messaging/whatsapp/get-started),
[access-tokens](https://developers.facebook.com/documentation/business-messaging/whatsapp/access-tokens).

## Build the client

```rust
// One business, one system user token (feature `reqwest`, on by default):
let client = meta_whatsapp_rs::client(std::env::var("WA_SYSTEM_USER_TOKEN")?)?;

// Multi-tenant: no default token; every call runs as a merchant (below).
let platform = meta_whatsapp_rs::client_builder()?.build()?;
```

Both are `Client::builder()` with the production transport
(`ReqwestTransport`: rustls, HTTP/2, `HTTPS_PROXY`), Graph API v25.0
(`ApiVersion::DEFAULT`), a 30 s timeout (`DEFAULT_TIMEOUT`) and
`RetryPolicy::default()` (3 retries, 250 ms base, 8 s cap). Everything can
be set explicitly, once, at startup:

```rust
let transport = ReqwestTransport::builder()
    .connect_timeout(Duration::from_secs(5))
    .build()?;
Client::builder()
    .transport(transport) // required: `ReqwestTransport`, or your own `HttpTransport`
    .access_token(token) // optional: the default token
    .api_version(ApiVersion::new(25, 0)) // pinned: moves only when you change it
    .timeout(Duration::from_secs(15)) // per request; default 30 s
    .retry(RetryPolicy {
        max_retries: 2,
        base_delay: Duration::from_millis(500),
        max_delay: Duration::from_secs(4),
    })
    .build()
```

A Graph proxy or mock server: pass
`GraphEndpoint::custom(base_url, ApiVersion::DEFAULT)?` to the builder's
`.endpoint(..)`; the token then goes to the proxy, never to
`graph.facebook.com`. Media downloads and the parent BSUID accounts call
still go to Meta's own hosts: to route every request through a proxy, set
it on the transport. `HTTPS_PROXY` keeps the stock transport as it is. A
proxy set in code: build two reqwest clients with it and pass them to
`ReqwestTransport::with_clients`, whose rustdoc shows how (no referer on
either; the second, which sends every request that carries the token,
with `credential_redirect_policy()`). `ReqwestTransport::with_client` is
deprecated for this reason: never hand it a client with reqwest's default redirect
policy: that one client sends the token too, and would forward it on a
redirect within an origin.

## Act as a merchant

```rust
let merchant = platform.with_token(merchant_token);
let text = OutboundMessage::text(to, "Your order has shipped.");
merchant.messages(phone_number_id).send(&text).await
```

`Client` is one `Arc` plus an optional token: clone it freely.
`with_token` shares the transport, connection pool and retry policy; only
the token differs. Each `meta_whatsapp_rs::client()` call builds a new pool, so never
build a client per request. Merchant tokens come from the vault
(`meta-whatsapp-rs-token-vault`).

Endpoint families hang off the client, scoped by id: `messages(pnid)`,
`media(pnid)`, `templates(waba)`, `authentication(waba)`,
`embedded_signup(app)`, `waba(waba)`, `phone_number(pnid)`,
`marketing(pnid)`, `signups(waba)`, `commerce(pnid)`, `flows(waba)`, …
Ids are distinct newtypes: a WABA id cannot go where a phone number id is
expected; numeric ones (`PhoneNumberId::new(…)?`, `WabaId`, `MediaId`, …)
refuse non-digits. `messages()` takes the phone number **id**, not the number.

## An endpoint meta-whatsapp-rs does not wrap

```rust
client
    .get_at(&[waba_id.as_str()]) // one verbatim, percent-encoded segment per element
    .query("fields", "id,name,timezone_id")
    .send()
    .await
```

`get_at`/`post_at`/`delete_at`/`request_at` keep auth, retries, error
decoding and the credential host allowlist. Mark a POST
`.idempotent(true)` only when replaying it cannot duplicate an effect.

## Pitfalls

- **Never `client.get(&format!("{id}/…"))`.** The literal-path builders
  split on `/`: an id from a database or a webhook such as
  `123/subscribed_apps` would address another Graph object with your
  token. `get_at` keeps it one segment (the test proves it).
- The token is attached only to the configured Graph endpoint (scheme,
  host and port), `https://lookaside.fbsbx.com` (media downloads) and one
  URL on `api.facebook.com`, `GET /{business id}/parent-bsuid-accounts`
  (`Business::parent_bsuid_account`); any other URL given to
  `client.request_url(method, url)`, another path or method on
  `api.facebook.com` included, fails with `Error::Validation` on `url`
  before a byte is sent. The check is on that URL: the stock transport
  follows no redirect that would carry the token (same scheme, host and
  port; the `3xx` comes back as `Error::Http`), and one to another origin
  without it.
- Never set a credential with `.header(..)`: the Authorization,
  Proxy-Authorization and Cookie headers are refused (`Error::Validation`
  on the name), with or without `.no_auth()`, and so is a URL with a user
  name or password (`Error::Validation` on `url`). Use `.bearer(&token)`
  or `.oauth(&token)`, which the same check covers.
- An employee system user sees nothing until the WABA is assigned to it:
  Graph error `200`, `ErrorKind::Permission`, not an HTTP 403.
- `ClientBuilder::build` fails without a transport (`Error::Config`);
  `meta_whatsapp_rs::client_builder` fails only when TLS cannot initialise.

## What meta-whatsapp-rs does not do

- No token refresh: system user tokens come from Business Settings,
  merchants' from Embedded Signup or `Business::system_user_access_token`,
  and an expired one (`ErrorKind::Authentication`, code 190) means a new one
  ([OPEN_QUESTIONS.md #8](https://github.com/vaam-apps/meta-whatsapp-rs/blob/main/docs/open-questions/embedded-signup-onboarding-merchants.md#embedded-signup-onboarding-merchants),
  decided on 2026-09-26: no refresh).
- `meta_whatsapp_rs::client` is both a module and a function
  ([OPEN_QUESTIONS.md #2](https://github.com/vaam-apps/meta-whatsapp-rs/blob/main/docs/open-questions/naming-and-publishing.md#naming-and-publishing),
  decided on 2026-09-26: it stays both).

## Related skills

`meta-whatsapp-rs` (install, features), `meta-whatsapp-rs-errors`, `meta-whatsapp-rs-testing`
(`ScriptedTransport` instead of the network), `meta-whatsapp-rs-token-vault`,
`meta-whatsapp-rs-production` (timeouts, retries and versions in production).
