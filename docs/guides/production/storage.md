# Production: pick the storage

Part of [Production](../production.md).

## 1. Storage

Everything stateful sits on two ports. The typed stores are built on
`KvStore`, so one adapter serves them all:

| Data | Port | Namespace | Lose it and |
| --- | --- | --- | --- |
| merchants' business tokens (`TokenVault`) | `KvStore` | `wa.token` | every merchant reconnects |
| Embedded Signup attempts (`SignupSessions`) | `KvStore` | `wa.es.session` | attempts in flight fail |
| OTP challenges and issue limits (`OtpService`) | `KvStore` | `wa.otp`, `wa.otp.rate` | codes in flight fail; limits reset |
| webhook dedup (`DedupGuard`) | `KvStore` | `wa.webhook.dedup` | Meta's retries are delivered again |
| inbox history (`InboxSink`, `Inbox`) | `ConversationStore` | tables `wa_*` | the history |

| | Memory | Postgres (`postgres`) | SQLite (`sqlite`) | Redis (`redis`) | MongoDB (`mongodb`) |
| --- | --- | --- | --- | --- | --- |
| `KvStore` | `MemoryKvStore` | `PostgresKvStore` | `SqliteKvStore` | `RedisKvStore` | `MongoKvStore` |
| `ConversationStore` | `MemoryConversationStore` | `PostgresConversationStore` | `SqliteConversationStore` | `RedisConversationStore` | `MongoConversationStore` |
| survives restarts, shared by instances | no | yes | survives restarts; the processes of one machine | yes, with persistence on | yes |
| expiry clock | the process | the database server | the process | the Redis server | the database server |
| maintenance | `apply_retention` (or a bot `RetentionSweeper`: by age and a cap per chat) on a schedule, when a retention is set | `migrate` at startup; `purge_expired()` every few minutes to hourly; `apply_retention` (or a bot `RetentionSweeper`) on a schedule, when a retention is set | `migrate` at startup; `purge_expired()` now and then; `apply_retention` (or a bot `RetentionSweeper`) on a schedule, when a retention is set | eviction policy `noeviction`, on an instance of its own; `apply_retention` (one script per number) or a bot `RetentionSweeper` (one script per conversation) in quiet hours | `migrate` at startup (dead key/value records go by a TTL index); `apply_retention` (or a bot `RetentionSweeper`) on a schedule, when a retention is set |
| limits | one instance | refuses U+0000 in ids and keys (message content keeps it, as bytes and `json`: search on bytes, no payload indexes) | one machine, never a network file system; refuses U+0000 in message ids, contacts and phone number ids; writes one at a time | a conversation store's inbox on one shard (one hash tag); TLS through `RedisTls` | a replica set (its writes are transactions); keeps U+0000 in ids and keys; milliseconds; an erasure or a history batch fits one transaction |

Postgres alone covers everything and is the simplest choice. Put the vault
on Redis only with persistence (AOF or RDB): a Redis that forgets on
restart forgets every merchant's token. And only with `noeviction`: every
key with a TTL there enforces a limit (OTP issue logs and cooldowns, dedup
markers, signup sessions), and a `volatile-*` policy evicts them silently
under memory pressure, handing out more OTP codes and delivering Meta's
retries twice. A full Redis then fails writes (`StorageError::Backend`):
size `maxmemory` for 7 days of dedup markers.

```rust
use std::sync::Arc;
use std::time::Duration;
use meta_whatsapp_rs::adapters::store::postgres::{self, PostgresKvStore, sqlx};

let pool = sqlx::PgPool::connect(&database_url).await?;
postgres::migrate(&pool).await?; // idempotent, takes a lock: any instance may run it
let kv = PostgresKvStore::new(pool.clone());
let purger = kv.clone();
tokio::spawn(async move {
    let mut every = tokio::time::interval(Duration::from_secs(600));
    loop {
        every.tick().await;
        if let Err(e) = purger.purge_expired().await {
            tracing::warn!(error = %e, "purging expired meta-whatsapp-rs rows failed");
        }
    }
});
let kv: Arc<dyn meta_whatsapp_rs::core::store::KvStore> = Arc::new(kv);
```

An upgrade across a migration that rewrites tables (migration 3, lossless
message content) is the exception: run `migrate` once from a one-off job
first ([section 7](go-live.md#7-before-going-live)).

Redis over TLS (`rediss://`) goes through `RedisTls` (feature `redis`),
not through redis's own TLS features, which meta-whatsapp-rs leaves off:
redis-rs builds its TLS configuration from rustls' process-wide default
crypto provider, and when a binary links both of rustls' providers
(aws-lc-rs, which reqwest and sqlx use here, and ring, which many other
crates bring) with no default installed, the first TLS connection panics.
`RedisTls` names aws-lc-rs itself, so it needs no default and ignores the
one you installed:

```rust
use meta_whatsapp_rs::adapters::store::{RedisKvStore, RedisTls};

let tls = RedisTls::builder()
    // A private CA; leave it out to trust the system's roots.
    .root_certificates_pem(std::fs::read("/run/secrets/redis-ca.crt")?)
    // If your Redis asks for a client certificate (`tls-auth-clients yes`).
    .client_auth_pem(
        std::fs::read("/run/secrets/redis-client.crt")?,
        std::fs::read("/run/secrets/redis-client.key")?,
    )
    .build()?;
let kv = RedisKvStore::new(tls.connect(&std::env::var("REDIS_URL")?).await?);
```

- **Trust**: the system's trust store by default, as the reqwest transport
  does (in a `scratch` or distroless image with no CA bundle, `build`
  fails: pass the CA). `root_certificates_pem` trusts those certificates
  *instead of* the system's. The certificate must name the URL's host: an
  IP address (`rediss://10.0.0.5`) needs an IP address in the certificate,
  a DNS name never covers it. `RedisTls::builder()` has no mode without
  verification: a URL with `#insecure` is refused.
- **The connection reconnects** on its own: the command that meets a
  dropped connection fails (it is not replayed, a compare-and-swap
  included) and the next one opens a new connection, which authenticates
  and selects the database again. Unlike `ConnectionManager`, it neither
  retries nor backs off: one attempt per command that finds no
  connection, bounded by the connection timeout. Timeouts are redis-rs's
  (1 s to connect, the handshake included, 500 ms per reply):
  `with_connection_timeout`, `with_response_timeout`.
- **Your own TLS configuration** (another verifier, your own provider):
  `RedisTls::from_client_config`, used as it is: a verifier of yours that
  accepts any certificate turns verification off, and that is your call.
  A connection you built yourself, with
  redis's TLS features and a provider you installed, still goes to
  `RedisKvStore::new` as before.
- Redis Cluster and Sentinel over TLS are not covered.

Every store adapter runs an executable conformance suite; `just test-live`
runs it against real Postgres and Redis.
