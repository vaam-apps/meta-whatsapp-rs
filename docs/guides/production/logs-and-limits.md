# Production: logs and limits

Part of [Production](../production.md).

## 3. Logs and observability

meta-whatsapp-rs logs through `tracing`; install a subscriber and filter with
`RUST_LOG`:

```rust
tracing_subscriber::fmt()
    .with_env_filter(tracing_subscriber::EnvFilter::from_default_env()) // RUST_LOG=info,meta_whatsapp_client=debug
    .init();
```

| Level | What |
| --- | --- |
| `debug` (`meta_whatsapp_client`) | each Graph request (method, path, attempt); each retry (error kind, Graph code, delay); OTP challenges issued and verified (challenge id only) |
| `warn` (`meta_whatsapp_webhooks`) | rejected deliveries (signature, size) and verification requests; changes kept untyped (field name); sink failures and events in flight elsewhere (the non-`200` answers); dedup leases that expired before the event was marked done |
| `warn` (`meta_whatsapp_client`) | the token vault failing to re-encrypt a record under the active key (retried on the next read) |
| `error` | signed bodies that are not webhooks (size and SHA-256 only); dedup markers that could not be written or released; a reply sent but not recorded in the inbox |

**Never logged:** tokens, the app secret, Embedded Signup codes, PINs, OTP
codes, request query strings (they can carry `client_secret` or a code),
and webhook payload values. Errors from the code exchange drop any text
that could contain the URL, and an unreadable send response
(`Error::Decode` from `Messages::send`, `Marketing::send` or an OTP issue)
carries neither the body nor serde's message: the response names the
recipient. Keep it that way in your code: do not log request bodies, the
signature header, `WebhookEvent`'s `Debug`, or anything from
`expose_secret()`. `TracingSink::new()` logs event kinds only;
`with_payload(true)` logs customer data. Request paths at `debug` contain
WABA and phone number ids: identifiers, not secrets.

Worth a metric: `WebhookEvent::kind()` counts, the `DeliveryReport`
(`delivered`, `duplicates`, `unparsed`), webhook answers by status (a
stream of `503`s means sinks outlast the dedup lease), `err.kind()` of
failed sends, and the count of `Unknown` events.

## 4. Limits, throughput and retries

| Limit (Meta) | Value | In meta-whatsapp-rs |
| --- | --- | --- |
| messages per number | 80/s by default, up to 1,000; inbound messages count too | `RateLimited` (130429), replayed within the retry budget; a batch paced per number by the bot crate's `Broadcast` and `Pacer` ([bots.md](../bots/broadcasts.md#9-paced-broadcasts)) |
| same user | about one message per 6 s, short bursts borrowed from later | `PairRateLimited` (131056), replayed within the budget; Meta suggests backing off 4^n seconds after that, which the paced broadcast does for that recipient only |
| templates to new users | portfolio messaging limit, 250 to unlimited per rolling 24 h | not tracked: count in your campaign queue |
| management endpoints | 200 requests/hour per app per WABA (5,000 for active WABAs) | don't list templates or phone numbers per request: cache them |
| number registration | 10 per 72 h | 133016 locks for 72 h, never retried |
| webhooks | answer with median ≤ 250 ms; size for ~3× outbound + 1× inbound | see [webhooks.md](../webhooks.md#3-answer-fast-what-the-sink-does) |

The client's defaults: 30 s timeout (`DEFAULT_TIMEOUT`), 3 retries with
full-jitter backoff from 250 ms to 8 s. Change them once, at startup:

```rust
use std::time::Duration;
use meta_whatsapp_rs::RetryPolicy;

let client = meta_whatsapp_rs::client_builder()?
    .timeout(Duration::from_secs(15))
    .retry(RetryPolicy { max_retries: 2, base_delay: Duration::from_millis(500), max_delay: Duration::from_secs(4) })
    .build()?;
```

Response bodies: a media download's body streams, and what bounds it is
yours (`Media::download_bytes`'s `max_bytes`, or the reads you make of
`Media::download`'s stream). An error answer to a download (an expired
URL, a proxy's or CDN's error page) is read to at most 64 KiB, then the
connection is dropped; Meta's error envelope is far smaller, so its
`Error::Api` is unchanged, and a longer body is an `Error::Http` with its
first bytes. That bound is the client's, on what the transport streams:
`ReqwestTransport` streams, and holds at most what it has received and
not yet handed over (a read buffer of a few hundred KiB on HTTP/1.1, up
to the 2 MiB stream window on HTTP/2); a transport of your own that keeps
the port's default `send_streaming` buffers the whole body through `send`
first. Every other request's answer is buffered by the transport, and
`ReqwestTransport` bounds it: at most `max_response_bytes` (builder
setting; `ReqwestTransport::with_max_response_bytes` for one built with
`with_clients`), 256 MiB by default (`DEFAULT_MAX_RESPONSE_BYTES`),
`None` for no bound, for 2xx and error answers alike. Those answers come
from the configured Graph endpoint or proxy, from `api.facebook.com` for
the Parent BSUID Accounts call, from a URL you pass to
`Client::request_url`, and from wherever a redirect to another origin
leads (followed without the token, up to 10 hops), so the bound is what
keeps a hostile or broken one from making the process buffer any size.
A `Content-Length` over it is refused before the body is read (not on
an answer that has none: to a `HEAD`, a 204 or a 304), and the body is
read chunk by chunk and refused as soon as it passes it (a body without
a length, chunked or ended by closing, included), on HTTP/1.1 and
HTTP/2; the answer is a `TransportError::Backend` saying
`response body exceeds <n> bytes`, never the body or the URL, not
retried, and the rest is not read: an HTTP/1.1 connection is closed, an
HTTP/2 stream reset.
The default leaves room for the largest JSON the client asks for:
analytics field expansions (`Analytics::pricing`, `conversation`,
`calls`) are unpaged, and a year of `HALF_HOUR` points broken down by
several dimensions can run to a hundred MiB; split such a range or raise
the bound. Lower it if nothing you call answers that much. A transport of
your own should bound its `send` too.

Sends are never replayed after a timeout or a 5xx. A campaign or
notification queue on top must be idempotent itself: tag each message with
`callback_data`, and before resending look for its status webhook (see
[getting-started.md](../getting-started.md#4-handle-errors)).
