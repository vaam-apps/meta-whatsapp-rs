# Production

**Goal:** run meta-whatsapp-rs on several instances without losing webhooks or
tokens, without leaking secrets or customer data into logs, and without
being surprised by Meta's limits or API versions.

Agent skills: [`meta-whatsapp-rs-production`](../../skills/meta-whatsapp-rs-production/SKILL.md),
[`meta-whatsapp-rs-storage`](../../skills/meta-whatsapp-rs-storage/SKILL.md). Design background:
[architecture.md](../architecture.md) (adapters, error tree, security
rules).

## The parts

The guide is split into pages, in reading order.

- [Storage](production/storage.md): 1. Storage.
- [Secrets and keys](production/secrets.md): 2. Secrets and keys.
- [Logs, limits, throughput and retries](production/logs-and-limits.md): 3. Logs and observability; 4. Limits, throughput and retries.
- [Before going live](production/go-live.md): 7. Before going live.
- [Retention and erasure on Postgres](production/retention.md): 8. Retention and erasure on Postgres.

## 5. Graph API version

- `ApiVersion::DEFAULT` is **v25.0**, the version Meta's docs used on
  2026-09-24, and the one meta-whatsapp-rs was tested against. Pin meta-whatsapp-rs by `rev` and
  the version moves only when you move the pin.
- To hold a version across a meta-whatsapp-rs upgrade:
  `.api_version(ApiVersion::new(25, 0))` on the builder
  (`meta_whatsapp_rs::core::config::ApiVersion`). Use the same value in the Embedded
  Signup page's `FB.init`.
- Before moving: read Meta's changelog for the new version, rerun your
  integration tests against a test WABA, and watch the `Unknown` count:
  webhook fields Meta adds arrive as `Unknown` instead of failing.
- Embedded Signup v2 and v3, including their public previews, are
  deprecated on 2026-10-15 (the matching `EsVersion` values are
  `#[deprecated]`); `LaunchOptions` targets v4 (the login configuration
  selects it).

## 6. Several instances

- **Shared stores** for everything in section 1; the memory stores give each
  instance its own dedup, limits and vault.
- **Clocks:** Postgres, Redis and MongoDB decide expiry by their own clock;
  keep all hosts on NTP. On MongoDB the clock also orders a key's versions
  once its tombstone is gone (ten minutes after a delete or an expiry): keep
  every replica-set member on NTP, so that a primary's clock, a failover
  included, never goes back by more than ten minutes, or a compare-and-swap
  could meet a version it had before.
- **One `Client` per process**, cloned; `with_token` per merchant. Each
  `meta_whatsapp_rs::client()` call creates a new connection pool.
- **Live inbox:** the broadcast channel behind SSE is per process. Relay
  events between instances yourself (Postgres `LISTEN/NOTIFY`, Redis
  pub/sub), or pin each merchant's browser and webhooks to one instance.
- **Queues:** a `ChannelSink` queue lives in memory and dies with the
  process. Persist before acknowledging anything you cannot lose.
- **Deploys and crashes:** a webhook delivery cut mid-way leaves a dedup
  lease that expires after 60 s; Meta's retry then delivers it. Nothing to
  do, as long as sinks are idempotent.
- **Load balancer or proxy in front of the webhook:** HTTPS with a valid
  certificate, body limit at least 3 MiB, no body rewriting or
  decompression (the signature covers the raw bytes), and a timeout longer
  than your slowest sink.

## The dev container

The repository's `.devcontainer/` is for working **on** meta-whatsapp-rs, not for
deploying it: the pinned Rust toolchain, `just`, `cargo-deny`, the `typst`
CLI, Postgres and Redis sidecars, and a default-deny egress firewall (it
fails closed) that still lets `graph.facebook.com` through. Inside it,
`just ci` and `just test-live` use the sidecars. Details:
[dev-environment.md](../dev-environment.md). To run the examples against
Meta from inside it, pass the tokens as environment variables; nothing in
the container stores them.
