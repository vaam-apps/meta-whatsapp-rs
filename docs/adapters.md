# How the adapters work

Part of [meta-whatsapp-rs architecture](architecture.md).

## Adapters (`meta-whatsapp-adapters`)

- `http::ReqwestTransport` (feature `reqwest`, rustls): streaming download,
  multipart, per-request timeout, error mapping (timeout → `Timeout`,
  connect → `Connect`, else `Backend`), a bound on every buffered body
  (`max_response_bytes`, 256 MiB by default, `None` for none; past it a
  `Backend` error naming only the bound, the body never drained: an
  HTTP/1.1 connection is closed, an HTTP/2 stream reset). A streamed body
  is its reader's to bound.
- `store::{MemoryKvStore, MemoryConversationStore}` (feature `memory`).
- `store::{PostgresKvStore, PostgresConversationStore}` (feature
  `postgres`, sqlx, embedded migrations, `wa_` table prefix configurable).
  Migration 4 adds `wa_window_events`, `wa_thread_owners`,
  `wa_synced_contacts` (keyed by business number and contact; a window
  event by business number and id) and `wa_identity_links`, a nullable
  `wa_messages.sender` (back-filled from the payloads already stored,
  indexed with the business number; a row the back-fill could not read,
  or that the previous revision wrote, gets it from the next erasure on
  its number, in Rust) and the indexes purge by age reads; it changes no
  existing column, so the previous revision keeps working beside it
  (writing no sender), but its `migrate` refuses the database.
  `erase_all` and `purge_before` delete in one statement each, under two
  transaction-level advisory locks (design D33): the **number lock**
  (`append` and `append_synced` take it shared, `erase_all` exclusive, so
  an append in flight is either erased with the rest or recorded after
  the erasure with a summary of its own, never left without one) and the
  **purge lock** (`purge_before` and `trim_conversations` exclusive,
  `erase_all` shared: purges and trims take turns, and an erasure and a
  purge never deadlock on rows their plans visit in opposite orders); a
  trim ranks each conversation's rows on the conversation index (no
  index of its own, no migration) and deletes, by id, only rows of its
  snapshot, so an append meanwhile is never lost, and a summary goes only
  while it still names a deleted message (an append that moved it keeps
  it); the group messages an erasure
  redacts or deletes are the number's, so the number lock covers them;
  `set_thread_owner` and `put_contact` one upsert
  whose update applies only when the stored record is not later. Every
  statement is a file under `sql/postgres/{kv,conversation}/`, rendered
  for the prefix once per store; migration 5 adds the functions
  `<prefix>conversation_purge_v1` and `<prefix>conversation_trim_v1`,
  which take the purge lock and run the purge or the trim in one round
  trip (versioned names: a change is a `_v2` beside them).
- `store::{SqliteKvStore, SqliteConversationStore}` (feature `sqlite`,
  roadmap L8; sqlx's SQLite driver with the library compiled in, no TLS;
  embedded migrations of their own, `migrations-sqlite/`, under the same
  `TablePrefix`). For one process on one machine (a CLI, an edge or
  desktop deployment, a small single-instance service, tests); several
  processes may share the file, never over a network file system. Every
  write is one `BEGIN IMMEDIATE` transaction: SQLite's write lock is
  taken first, so each write reads, decides in Rust and writes as one
  step, across processes too (`store::sqlite::open` sets a 30-second busy
  timeout). Times are `INTEGER` microseconds; identifiers `TEXT`
  compared byte for byte, refusing U+0000 as on Postgres; content
  `BLOB` (UTF-8 bytes) and payloads JSON text, so U+0000 round-trips.
  The key/value store decides expiry with the application's clock (an
  injectable `Clock`) and draws versions from one counter row
  (`wa_kv_version`) under the write lock. `store::sqlite::memory` is a
  private in-memory database on one connection the pool never closes.
  `trim_conversations` (roadmap B4) is one write transaction too: it
  ranks each conversation's rows on the conversation index, deletes the
  summaries whose latest message ranks beyond the cap, then those rows;
  appends wait for the write lock, so none is ranked half-way or lost.
- `store::RedisConversationStore` (feature `redis`, roadmap L8): every
  key under `<prefix>{conversations:<prefix>}`, one hash tag per store
  (it names the prefix), so a store's inbox is one slot (one shard on
  Cluster; stores of other prefixes hash elsewhere, which spreads inboxes) and every write is one Lua script over it; status updates are
  a compare-and-swap decided in Rust, as on Postgres; history, the
  conversation list, window events and contacts page with
  `ZRANGEBYLEX` over sorted sets of 16-hex-digit times and ids (byte
  order is time order); the scripts compare strings byte by byte, never
  with Lua's locale-dependent `<`. A purge of every number runs one
  script per number. `trim_conversations` (roadmap B4) runs one script
  per conversation (from a set of each number's conversations with a
  history, `B:c:<pn>`), each deleting at most 1024 of its oldest rows
  beyond the cap (and the summary when its latest message is one of
  them), so a conversation further over takes several; each is atomic
  with the appends, so an append is never lost. Needs `noeviction` and
  persistence (AOF or snapshots): the history is data.
- `media::FfmpegConverter` (feature `ffmpeg`): core's
  `media::MediaConverter` port over an `ffmpeg` binary the integrator
  installs, run with `tokio::process` (no shell) and fixed literal
  arguments; nothing is linked. The input goes on stdin and the result
  comes from stdout (no file); `-protocol_whitelist pipe` and a
  `-format_whitelist` of recording formats keep a crafted input from
  making ffmpeg open a file or a URL (MP4 data references, the one
  reference those formats carry, are not followed: ffmpeg's defaults,
  pinned by a test); the process gets no environment but `PATH` (no
  `FFREPORT`); input, output (the upload limit), run time and any single
  allocation in ffmpeg (`-max_alloc`, 16 MiB: a header declaring an
  absurd sample rate) are bounded, the process killed past the output
  and time bounds; an MP4 whose index follows its media data is put
  index first in memory before ffmpeg reads it (a pipe cannot seek
  back); its stderr is drained and never kept (it names files); an input
  that decodes to no audio fails (`-abort_on empty_output`), and the
  output is checked to be mono Ogg Opus. Images (a static WebP sticker,
  a JPEG, a PNG; roadmap L19b) are made from a PNG or a JPEG only:
  checked by the input's first bytes before ffmpeg starts, and by
  ffmpeg's own detection (`-format_whitelist png_pipe,jpeg_pipe`); a
  PNG walked chunk by chunk first (one cut short refused, its text and
  EXIF chunks, any colour profile over 16 KiB or after the first, and
  anything after its end not passed on: ffmpeg inflates every `zTXt`
  and every profile and keeps them); a JPEG walked segment by segment
  (one cut short, or with a length running past the end, refused; only
  the segments ffmpeg reads whole passed on, its tables, frame header,
  scans and their data, the JFIF and Adobe segments at their fixed
  size, its colour profile when it is one chunk of at most 16 KiB (as a
  PNG's: each keeps one profile of at most 16 KiB; a profile in several
  chunks is dropped), and in place of its EXIF a minimal one of the
  Orientation alone:
  ffmpeg copies an EXIF value once for every entry pointing at it, and
  reads every `APP1`); the
  first frame, no metadata, at most 32 Mi pixels (`-max_pixels`) and
  256 MiB a single allocation; brought under the format's limit by a
  fixed ladder of sizes and qualities (each attempt killed once past
  it, the whole ladder within the timeout), the result's header
  checked. An animated sticker (roadmap L19c) is made from a GIF only
  (its first bytes, then `-format_whitelist gif`; ffmpeg 6.1 reads no
  animated PNG or WebP from a pipe), walked block by block first: one
  cut short or with a block GIF does not define is refused, and so is
  one out of bounds (a canvas over 2 Mi pixels, fewer than 2 frames or
  more than 500, more than 100 of 512 × 512 or larger, longer than
  10 s), and ffmpeg gets it without its comments, plain text and
  application extensions, with only the last graphic control extension
  before each frame, and without anything after its trailer (ffmpeg holds them in memory with the first frame);
  `libwebp_anim` on a fixed ladder of sizes, frame rates and qualities,
  256 MiB a single allocation (the whole file is one packet), and the
  result's chunks checked (`VP8X` with the animation flag, `ANIM`
  before the `ANMF` frames, none outside them); frames all alike, which
  libwebp makes a still image of, are refused. An empty or oversized
  input (or a result over the limit
  after every attempt) is a `ValidationError` on `input`; every other
  failure an `Error::Conversion` (see Error tree).
- `store::RedisKvStore` (feature `redis`; CAS via Lua). Requires the
  `noeviction` policy: every key with a TTL here enforces a limit (OTP
  issue logs, dedup markers), and Redis evicts silently.
- `sink::{ChannelSink, BroadcastSink, FanoutSink, FilterSink, FnSink,
  TracingSink}` — feature `sinks`, generic over the event type, `Debug`
  redacted. `BroadcastSink<E>` is still an `EventSink<E>` (the port is
  unchanged) but wraps each event in one `Arc` and publishes
  `Arc<E>` on its tokio channel, so its subscribers and the SSE helper
  share that allocation. (The inbox sink needs webhook event types, so it lives in the
  facade: `meta_whatsapp_rs::inbox::InboxSink`.)
- Postgres: one table-wide version sequence (versions never reused, even
  after purge); deleted keys leave marker rows purged after 10 minutes;
  migrations are templates with a validated table prefix and a per-prefix
  history table, applied under a database-wide lock. **Message content
  keeps U+0000** (decided by the owner, formerly `OPEN_QUESTIONS.md` #18):
  Postgres `text` cannot hold it and `jsonb` refuses a `\u0000` escape, so
  `kind`, `text` and the summary's preview are `BYTEA` (`kind_utf8`,
  `text_utf8`, `last_text_utf8`, the UTF-8 bytes) and `payload` and
  `error` are `json` (`payload_json`, `error_json`, the text as written);
  migration 3 converted the older `text`/`jsonb` columns in place, in one
  transaction, and existing rows kept their content (a U+FFFD an older
  revision stored for a NUL stays U+FFFD); it refuses to run under an
  object of the operator's own that depends on the payload or error
  column (an expression index there would fail every later insert of a
  payload holding a NUL), and a content column that is not UTF-8 reads as
  `StorageError::Corrupt`. The cost is SQL-side: search
  on bytes (`position(convert_to(…) IN text_utf8)`), no index or field
  extraction on a payload holding a NUL. Ordering never involves content.
  **Identifiers refuse U+0000**: ids, contacts and phone number ids stay
  `TEXT COLLATE "C"` (Meta never assigns one with a NUL), as do
  `KvStore` keys; memory and Redis accept it there, and the key/value
  conformance suite allows either answer but never another key.
  `KvStore` values are `BYTEA`. `messages.id` is the primary key on its
  own, so
  a message id is stored once per store whatever the business number (the
  memory store does the same; `OPEN_QUESTIONS.md` #33). The SQLite and
  Redis stores (roadmap L8) key a message by business number and id and
  keep that rule with a separate index (`wa_messages_id_idx`, unique;
  `{conversations:<prefix>}:id:<id>`), which ids unique per number would drop.
  `conversation_conformance::ids_are_stored_once_per_store` (outside
  `run`: the port allows either answer) pins today's rule; every adapter
  passes it.
- Redis: per-namespace version counter (a per-key counter would leak one key
  per dedup marker forever); every mutating op is one Lua script. **TLS**
  (`rediss://`, roadmap L21c) is `store::RedisTls`, not redis-rs's TLS:
  redis-rs builds its rustls configuration from the process-wide default
  provider, which panics when both aws-lc-rs and ring are linked and none
  was installed. `RedisTls` builds the configuration on an explicit
  aws-lc-rs provider, does the handshake (tokio-rustls) and hands the
  stream to redis-rs's `MultiplexedConnection::new_with_config`;
  `RedisTlsConnection` reconnects on its own. An integrator-built
  connection still works.
- MongoDB (feature `mongodb`, roadmap S17; `store::mongodb`, on a replica
  set): `MongoKvStore` makes every operation one document's atomic update
  (an aggregation pipeline computing version, value and expiry from the
  document as it was, against the server's `$$NOW`), compare-and-swap
  filtered on the expected version of a live record; a delete leaves a
  tombstone keeping the version, which a TTL index removes ten minutes
  later, and a version is the larger of the stored one plus one and the
  server's milliseconds times 2^20, so a key's versions keep increasing
  after its document is gone (as long as the primary's clock does not go
  back by more than those ten minutes). `MongoConversationStore` writes
  what touches several documents in one multi-document transaction
  (snapshot reads, majority writes), tried again after a write conflict
  for a budget (10 s, `with_busy_after`), then `StorageError::Busy`; every
  append writes its conversation's summary (its `appends` counter), since
  snapshot transactions conflict on writes only: that write orders an
  erasure against an append of its conversation, as Postgres' number lock
  does. Content is BSON strings, U+0000 kept, payloads and errors their
  JSON text; identifiers are kept exactly too; instants are milliseconds;
  ids once per store (the message's `_id`). The collections are named
  after the Postgres tables, with no prefix setting.
- reqwest: errors never carry the request URL; redirects send no `Referer`
  (it would carry the query to the redirect target), and a request that
  carries a credential header follows no redirect that would keep it (see
  "Credentials never leave Meta"); `HTTP(S)_PROXY` is honoured.
- Live tests are named `live_*`, read `META_WHATSAPP_RS_TEST_POSTGRES_URL` /
  `META_WHATSAPP_RS_TEST_REDIS_URL` / `META_WHATSAPP_RS_TEST_REDISS_URL` (a
  TLS Redis requiring client certificates; its CA and client PEM files in
  `META_WHATSAPP_RS_TEST_REDISS_CA`, `…_CLIENT_CERT`, `…_CLIENT_KEY`) /
  `META_WHATSAPP_RS_TEST_MONGODB_URL` (a single-node replica set, with
  `directConnection=true`; roadmap S8), skip when unset, and **fail** when unset under
  `META_WHATSAPP_RS_REQUIRE_LIVE=1` (`just test-live` sets it). Every `KvStore`
  adapter runs `store::conformance`, every `ConversationStore` adapter runs
  `store::conversation_conformance` (including concurrency, collation and
  real-time expiry under load). The SQLite adapters run both in
  process (`just test`); the Redis conversation store's suite is live
  (`live_redis_conversation_*`), and so are the MongoDB stores' suites
  (`live_mongodb_kv_*`, `live_mongodb_conversation_*`, roadmap S17).
