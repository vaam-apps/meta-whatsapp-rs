# Production: the go-live checklist

Part of [Production](../production.md).

## 7. Before going live

- Business verified; payment method in WhatsApp Manager (yours and each
  merchant's); templates approved in every language you send.
- Tech Provider: App Review passed with Advanced access; Embedded Signup
  domains and configuration set ([embedded-signup.md](../embedded-signup.md)).
- Solution Partner ([embedded-signup.md](../embedded-signup/solution-partner.md#solution-partner-mode)):
  - the system user's token, id and your credit line id in the secret
    manager and configuration; a currency for every merchant (or a
    default);
  - the approval gate: onboarding through `onboard_with_approval` (plain
    `onboard` is refused), reserving the WABA for the merchant in one
    atomic write, and `resume_with_approval` for tokens stored before the
    deployment became a Solution Partner;
  - `PartnerRemoved` wired to `revoke_credit_line` (to
    `revoke_business_credit_line` when it names no WABA) at once, a
    coexistence disconnection included (the owner's decision,
    2026-09-25; a merchant who reconnects onboards again with
    `reshare_after_revocation`), ignoring one whose
    `waba_info.solution_partner_business_ids` does not list your business
    (a Multi-Partner Solution you are not in);
  - `PartnerAppUninstalled` wired to `offboard`, **only when its
    `waba_info.partner_app_id` is your app id**;
  - key rotation walking every WABA ever onboarded, offboarded ones
    included, and every business revoked by id (`rotate_business`),
    collecting failures instead of stopping at the first: the credit
    ledger is sealed with the vault keys;
  - alerts on `CreditError::Reconcile` and on a
    `CreditError::RevocationIncomplete` that is not retryable: both need a
    person and Meta Business Suite (both are `ErrorKind::Unknown`); a
    retryable one (Meta has not confirmed a `DELETE`, a pending share not
    found yet, a ledger write) is called again later; a share whose
    answer was lost (`Reconcile`) is never retried at once;
  - an admin action for a pending share Meta never lists (a revocation
    that keeps answering `share_pending`), on a staff-only route: after
    checking the WABA's funding in Meta Business Suite,
    `clear_pending_share` with the operator id of the authenticated staff
    session (not a name or an email: it is sealed in the ledger for as
    long as the WABA's credit record), acknowledging a funding it reports
    only once Business Suite shows it is not your line;
- Webhook fields subscribed; alerts wired ([webhooks.md](../webhooks.md#8-operational-alerts)).
- Secrets from the secret manager, none in the repository or the database.
- Inbox history's retention chosen (kept by default; `with_retention` on
  the conversation store and a scheduled `apply_retention`, or a
  `RetentionPolicy` with an age and a cap per chat run by a
  `RetentionSweeper`, bots.md § 11), and, if
  your privacy obligations require erasure, the whole procedure of
  [section 8](retention.md#8-retention-and-erasure-on-postgres) wired, not
  `ConversationStore::erase` alone: every identity (`Inbox::identities`),
  `Inbox::erase_all` on each of the merchant's numbers, your own copies,
  outbox rows and dead letters, Meta's contact book
  (`PhoneNumber::delete_contact_book_entry` for each BSUID, the others
  skipped with `UserId::is_bsuid`), an
  erasure journal, and a second erasure after 7 days
  ([cms-inbox.md](../cms-inbox/erasure.md#8-erasing-a-customer-and-retention)).
- [OPEN_QUESTIONS.md](../../../OPEN_QUESTIONS.md) read: its defaults (OTP
  issue limit, PIN policy, no token refresh) were decided on 2026-09-26,
  and some decisions are not built yet (Redis TLS). Dead letters for
  webhook events a sink refuses permanently are built (L21a) but off until
  you give the handler a store
  ([webhooks.md § 9](../webhooks/dead-letters.md#9-dead-letters)). The OTP namespace is
  required since d67b3ac; a revoked message keeps its content in the inbox
  (decided on 2026-09-25).
- Upgrading from an older meta-whatsapp-rs revision, per commit crossed:
  - e40b86f: outstanding OTP codes become `NotFound` once (their store
    keys now include the sending number), and issue limits restart
    ([otp-login.md](../otp-login.md#3-wire-the-service)).
  - 4b47bf7: a custom `ConversationStore`'s `update_status` takes the
    business `phone_number_id` first.
  - 6d50701 and a9593f3: a custom `ConversationStore` must implement
    three new methods, `append_synced`, `fill_media_placeholder` and
    `revoke`, and pass `conversation_conformance::run`
    ([cms-inbox.md](../cms-inbox/setup.md#1-storage-postgres-and-migrations)).
  - af5b1f8: that suite also fails a custom store that fills a revoked
    placeholder or lets a revoke's tombstone into the conversation
    summary.
  - 8238853: OTP codes in flight answer `Invalid` once (the code hash
    now covers its store key).
  - 8238853 and 7e4801f: `OtpService::new` refuses a namespace with edge
    whitespace, control or format characters (`Error::Config`); fixing
    it changes the store keys, so codes in flight answer `NotFound` once
    and limits restart ([otp-login.md](../otp-login.md#3-wire-the-service)).
  - PR #7, lossless message content (the owner's decision of
    2026-09-25): Postgres migration 3 rewrites the inbox tables, and an
    older revision cannot run against them afterwards. In this order
    (details and a pre-flight query: the `meta_whatsapp_adapters::store::postgres`
    docs, "Upgrading to lossless content"):
    1. **Back up** `wa_messages` and `wa_conversations` of every table
       prefix. The only way back is a restore, which loses what was
       recorded after the upgrade: webhooks the new instances acknowledged
       are not delivered again, and replies sent meanwhile leave the
       history.
    2. **Stop every instance of the older revision** that writes to them
       (webhook receivers, anything calling `Inbox::send`). That pauses
       every webhook consumer, OTP delivery statuses and `PARTNER_REMOVED`
       revocations too; Meta's backoff decides how long the backlog takes
       afterwards. An older instance left running fails on every content
       statement (500s Meta redelivers, a reply sent but not recorded).
    3. **Drop the objects of your own** on `kind`, `text`, `payload`,
       `error` and `last_text` that the pre-flight query lists. Migration
       3 refuses to run under anything on `payload` or `error` (an
       expression such as `payload->>'type'` would fail every later
       insert of a payload holding a NUL); Postgres refuses views, rules,
       trigram and full-text indexes on the others; triggers and functions
       that name those columns are not checked and would fail every
       insert, so rewrite them. Plain b-tree indexes on text are kept.
    4. **Run `migrate` once, from a one-off job**, per table prefix, with
       a `lock_timeout` and no `statement_timeout` on its connection, and
       free disk for a copy of `wa_messages` and its indexes. It locks
       both tables for the rewrite: 200,006 messages (a 153 MB table)
       took 1 to 2 seconds on a local Postgres 18.
    5. **Update SQL of your own**
       ([cms-inbox.md](../cms-inbox/setup.md#1-storage-postgres-and-migrations)).
    6. **Start the new revision.**

    Existing rows keep their content; a NUL an older revision stored as
    U+FFFD stays U+FFFD. A custom `ConversationStore` now receives U+0000
    from the inbox, which no longer replaces it: one on `text` or `jsonb`
    fails its webhook batches and logs replies as "message sent but not
    recorded" until it keeps content exactly (the conformance suites say
    so).
  - The revision that adds `EmbeddedSignup::clear_pending_share` adds an
    audit trail to each WABA's credit record (`cleared_shares`). An older
    revision knows nothing of it: rolling back, or running an older
    revision beside a newer one, drops the trail whenever the older one
    writes that record. From that revision on, fields a later revision
    adds to a credit record or an audit entry are kept. Keep your own
    append-only log of each returned `ClearedShare` too.
  - The pull request of roadmap L5 (the `ConversationStore` port
    change): a custom `ConversationStore` must implement fourteen new
    methods (`message`, window events, thread ownership, synced contacts,
    identity links, `identities`, `erase_all`, `purge_before`; `erase`
    is provided) and pass `conversation_conformance::run`, under each
    `ErasureMode` it offers. Postgres migration 4 adds four tables, a
    `sender` column on `wa_messages` and four indexes on the existing
    tables, and changes no existing column: the previous revision keeps
    working beside it, but its `migrate` then refuses the database, so
    upgrade every instance that migrates at startup. It back-fills the
    sender of every inbound message already stored (one `UPDATE` of
    those rows): on a large inbox, run it from a one-off job with a
    `lock_timeout` (reads and writes of `wa_messages` wait meanwhile).
    An instance of the previous revision takes none of the advisory
    locks that keep an erasure and the appends in flight consistent, and
    writes no sender: the next erasure on a number fills in the senders
    missing there (from the payloads, in Rust) before it matches, but a
    group message such an instance records while an erasure runs is
    missed. Finish the upgrade before you erase.
  - Nothing else is back-filled: rows and conversation summaries
    recorded before an upgrade stay as they were written (synced history
    recorded before 6d50701 keeps the unread count and window it moved,
    for instance).
  - The pull request of roadmap B4 (retention and auto-delete): a
    custom `ConversationStore` must implement one new method,
    `trim_conversations` (the cap per chat), and pass
    `conversation_conformance::run` again. No migration: the Postgres
    store ranks rows on the existing `messages_conversation_idx` and
    takes the existing purge lock.
- **Media conversion** (feature `ffmpeg`, off by default): Meta converts
  nothing, so a recording becomes a voice message's Ogg Opus, an
  image a sticker's static WebP or a JPEG or PNG under the 5 MB limit,
  and a GIF an animated sticker's WebP, on your side.
  `meta_whatsapp_adapters::media::FfmpegConverter` runs an `ffmpeg` you
  install on the host (built with libopus, and libwebp for stickers,
  which gives it the `libwebp` and `libwebp_anim` encoders; the library
  links none, and the service's image carries none, so its licence is
  that of the build you choose). Point
  `with_program` at an absolute path, call `check_for` with the formats
  you convert to (`check()` for voice alone) at startup so a missing
  binary or encoder fails there (`ConversionError::BinaryMissing`,
  `EncoderMissing`) rather than at the first upload, and bound how many
  conversions run at once (each is a process on about a CPU core for up
  to its timeout, an image's or an animation's attempts one after
  another; the converter
  queues nothing). It caps each allocation in `ffmpeg` (16 MiB for
  audio, 256 MiB for an image, which may have up to 32 Mi pixels, and
  for an animation, whose whole file is one packet: a GIF of up to 2 Mi
  pixels, 500 frames (100 of 512 × 512 or larger) and 10 s, which took
  some 170 MB at worst) but not the process's total memory: give it a cgroup, or point
  `with_program` at a wrapper script that sets `ulimit -v` and then
  `exec`s `ffmpeg` (`exec`, so that a timeout kills `ffmpeg` itself).
  Before `ffmpeg` reads an image, the converter takes out what `ffmpeg`
  would multiply in memory: a PNG's text chunks, a JPEG's metadata
  segments (its EXIF reduced to the orientation, which is still
  applied; XMP and comments dropped), and any colour profile but one of
  at most 16 KiB (a JPEG's in a single chunk: a profile split over
  several chunks is dropped, and that image loses its colour profile),
  so that an image of a few hundred kilobytes cannot
  take gigabytes (a 658 KB JPEG of ten crafted EXIF segments took ffmpeg
  6.1 to 8.4 GB). A JPEG or PNG cut short is refused before `ffmpeg`
  starts. The
  process inherits no environment but `PATH`; a build that needs
  `LD_LIBRARY_PATH` sets it in such a wrapper.
  Its input and run time are bounded (64 MiB and 60 s by default; a
  sticker from a large photo spends most of it on a first attempt at the
  photo's own size, about 18 s for 24 megapixels on 4 cores, and an
  animated sticker re-encodes every frame at each attempt, so do not
  lower it for stickers), the result to its format's limit (16 MiB for
  voice, 100 000 bytes for a sticker, 500 000 for an animated one,
  5 000 000 for an image), and
  `ffmpeg`'s own diagnostics are
  never logged: they name files and URLs. Its failures are
  `Error::Conversion` (retry only `Timeout`; none was sent to Meta).
  CI proves it against a real `ffmpeg` (docs/dev-environment.md).
