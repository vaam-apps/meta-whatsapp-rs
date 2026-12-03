# How the bot framework works

Part of [meta-whatsapp-rs architecture](architecture.md).

## Bot framework (`meta-whatsapp-bot`)

A `Bot` is an `EventSink<WebhookEvent>`, so it sits behind
`WebhookHandler` and its `DedupGuard` like any sink. Per event, in this
order:

1. **Ban.** A received message from a banned sender stops here: no match,
   no middleware (so no read receipt or typing indicator), no command, no
   listener. `Refusals` hears of it as `Refusal::Banned`.
2. **Match.** For a received message: typed text or an image or video
   caption (unless `BotBuilder::commands_from_captions(false)`) the
   `CommandParser` accepts, or a reply button, list row or
   template quick-reply button whose id is a registered payload. A match
   sets `Ctx::invocation`; a parsed name no command has sets
   `Ctx::unknown_command`.
3. **Middleware**, in registration order; each gets the context (the
   match included) and `Next`, and not calling it stops the event.
4. **The command's guards**, in order (scope, owner, undeclared flags
   on a command that declares any, cooldown last so a refusal starts
   none; for a subcommand, its parent's scope and owner first; a command
   that declares no flag reads none), then its handler; else the
   unknown-command handler, if one is registered; else the listeners,
   which get every other event too. A subcommand's cooldown is kept
   under the key of its path (`order status`), the same digest over
   `wa.bot.cooldown`, so a command's key does not change when it gains
   subcommands.

Standby copies, echoes and synchronized history are other events: they
never run a command. Zaileys, whose framework features this mirrors,
runs middleware for commands only and after their guards; here it runs
for every event, after the ban and the match.

- **Traits with defaults**: `Outbound` (`ClientOutbound`, the client's
  `messages(pn).send` and read receipts), `CommandParser` (`PrefixParser`;
  it also normalizes names, so case folding is its option), `AccessPolicy`
  (`AccessList`), `Cooldowns` (`KvCooldowns`), `Refusals`
  (`ReplyRefusals`), `ErrorHandler` (`LogErrors`), `MarkdownRenderer`
  (`markdown::Renderer`) and its `Escape` (`NoEscape`; `WordJoinerEscape`
  opt-in), `HelpFormatter` (`CategoryHelp`; the help command's name,
  description and default category are builder options). Each has an
  `Arc<T>` implementation, so one instance serves several bots. Not
  traits: the order above, and the reply helpers' target (the group, else
  the BSUID, else `+<wa_id>`, quoting), which `Ctx::send` bypasses.
- **Identity** is the BSUID first (`BotSender::key`), else `wa_id`. Bans
  and owners listed by phone number cannot match a sender without one.
- **Cooldowns** are a typed store on `KvStore` (namespace
  `wa.bot.cooldown`, key: SHA-256 of the length-prefixed business
  number, command and user key, so no phone number is stored), started
  with `put_if_absent`: atomic across instances sharing the store. A
  refusal writes a marker in `wa.bot.cooldown.notice` expiring with the
  cooldown, and only the refusal that creates it tells the user, so
  repeated attempts get one notice per period. Records expire in place:
  invisible at once, deleted by Redis itself or by `purge_expired` on the
  memory, Postgres and SQLite stores.
- **Errors**: a handler's error is logged (kinds only) and acknowledged
  by default, because an error answers `500` and Meta redelivers the
  whole batch, repeating replies already sent; a transient failure is
  then lost but for the log (the webhook dead letters of roadmap L21a take
  only an error a sink classifies as permanent, and the bot classifies
  none). `PropagateErrors` opts into
  redelivery. The `ErrorHandler` gets the context from before the
  middleware (the match set, a middleware's values not). After
  `Bot::unload`, delivery fails with `SinkError::Closed`.
- **Plugins** are compiled in (`Plugin::setup` registers commands,
  middleware and listeners; `on_unload` at `Bot::unload`). No dynamic
  loading or hot reload: Rust has no stable ABI.
- **Command menu**: `Bot::sync_command_menu` sends the visible commands
  through the client's conversational automation call, under its limits
  (30 commands, names up to 32 characters, descriptions 1 to 256).
- **Markdown**: `markdown::Renderer` (pulldown-cmark) converts CommonMark
  to WhatsApp formatting and packs blocks into messages of at most 4096
  (the client's `TEXT_BODY_MAX_CHARS`), measured in UTF-16 code units
  since Meta does not say which unit it counts (never fewer than the
  client's count of characters), never cutting a code block that fits.
  Code a fence cannot hold and emphasis inside a word go out as plain
  text. A table is padded columns while a padded row fits 60 characters,
  else one `header: value` line per cell, and either only while it is at
  most twice the table's unpadded rows (or one message), else those rows:
  a reply's length, so its number of billable sends, stays proportional
  to the Markdown's (both limits are `Renderer` options). Meta documents
  no escape syntax: the default leaves text as written, so copied
  addresses, codes and commands work;
  `WordJoinerEscape` (U+2060 around literal markup characters, copied
  along with the text) is the opt-in.
- **Listeners** name what they get: received messages, one message
  `type`, an event kind (checked against `WebhookEvent::KINDS` at build),
  or everything.
- **Paced broadcasts** (`broadcast`, `pacer`): a `Broadcast` sends one
  message, or one per recipient, from one business number through an
  `Outbound`, each send (retries included) after a slot of the number's
  `Pacer`, up to a configurable number in flight; `run` returns a report
  per recipient, and a `BroadcastHandle` gives progress and a cancel
  (no send starts after it, and the slots waited for go back; sends in
  flight finish). The pacer is a `RateLimiter` (default `TokenBucket`:
  per number, in this process, evenly spaced at `Rate::DEFAULT`, 80 a
  second, Meta's `throughput` default, with per-number rates settable
  while running, a burst and a slow-down on throttling whose factor,
  spacing and recovery are settings), a `SlowDownRule` (which errors slow
  a number down, default `ThrottlingErrors`) and a `Timer` (a `Clock`
  that can wait until a deadline: `SystemClock` on Tokio, `ManualClock`
  in tests). A limiter reserves (takes a `SlotRequest`: number, now,
  cost; returns a `Reservation` with the wait) rather than waits, and
  can take an unused slot back, so a shared one, across replicas, is a
  `RateLimiter` too: `KvRateLimiter` (opt-in, roadmap B2b), a typed store
  on `KvStore` (namespace `wa.bot.pacer`, no new port) keeping each
  number's schedule, slow-down and raised rate as a versioned record
  booked by `compare_and_swap`, a bounded number of attempts under
  contention (then `StorageError::Busy`), failing closed when the store
  does, and assuming the replicas' clocks synchronized (a skew lets up
  to `⌈skew × rate⌉` more into a one-second window); without it each
  replica has its own budget. `RateLimiter::raise_rate` (default: raises
  nothing) is how a throughput upgrade reaches a limiter, in this
  process (`TokenBucket`) or for every replica (`KvRateLimiter`), never
  lowering a rate. Failed sends go to a `BroadcastPolicy` (default
  `Backoff`, on `ErrorKind`: the pair limit defers one recipient on
  Meta's `4^X` schedule, throughput retries, a number in maintenance
  (`131057`) is retried every 20 s, the per-user marketing limit is
  reported, number-wide kinds stop the run and so do a template's own
  refusals when everyone gets the same message; every delay capped), but
  a send is repeated only when `Error::may_resend` holds, whatever the
  policy (enforced outside it; the client's rule too).
  `BroadcastBuilder::client` turns the client's own replays off
  (`Client::with_retry`), so every retry is paced. A person listed twice
  is sent once (`BroadcastBuilder::dedupe`); each line can go to a
  `ReportSink` as it settles instead of the report
  (`BroadcastBuilder::report_to`), so memory does not grow with the
  lines; the run keeps its own time, so a wall clock stepping back
  neither pauses the pacer nor puts off a retry.
  `BotBuilder::pacer` wraps a bot's outbound in a `PacedOutbound`, so its
  replies, read receipts and typing indicators share the budget and slow
  it down when throttled (a bot built on a client retries there, each
  retry paced, instead of in the client); `Ctx::pacer` hands the pacer to
  handlers; `PacedGroups` and `PacedGroup` wrap the client's group
  operations the same way, and `Pacer::acquire` is the hook for any other
  call. No new port and no persistence: a run lives in memory.
- **Durable jobs** (`jobs`, roadmap B3, B3b; design D29): a `JobStore`
  keeps `Job`s (a number, a due time, the recipients each person once, a
  JSON payload); by default `KvJobs`, a typed store on `KvStore`, no
  port of its own. `KvStore`
  has no range scan, so due times are bucketed by the minute: a job's id
  is appended to its minute's page by compare-and-swap (256 ids a page,
  then the next page; a due time already past, to the current minute's),
  and a `cursor` record names the oldest minute still to read. A `JobRunner` reads from the cursor up to now, claims
  each due job by compare-and-swap (pending, or claimed under an expired
  lease, to claimed with a lease naming it), and sends through a paced
  `Broadcast` whose outbound checks before each send that the job is
  still its own and not cancelled (renewing the lease) and creates the
  recipient's marker with `put_if_absent` before the request, then
  reads the job once more (a cancel or a re-run meanwhile: no request):
  a "sending" marker nobody completed is an outcome unknown, never
  resent (at most once, not exactly once). It moves the cursor past a
  minute whose jobs are all settled, keeping that minute's page
  versions in it, reads that minute again and moves it back if it
  changed meanwhile (every tick starts by the same second read, so a
  runner failing between the two loses nothing), and indexing into a
  minute behind the cursor moves the cursor back, so no job is skipped
  by a race. A pass that leaves recipients provably unsent
  (`Error::may_resend`, a stop, a store failure) is retried with backoff,
  then stopped. A message's id is kept for its status webhooks: a
  `131049` marks that recipient for 24 hours (`JobStore::observe`,
  `JobFeedback`), and a re-run (`JobStore::rerun`) skips them. The job
  store is a trait (`JobStore`, B3b), object-safe and held by the runner
  as an `Arc<dyn JobStore>`: scheduling, cancel, re-run, reads, the
  `131049` feedback, and the runner's own steps (claiming what is due,
  holding the claim, each recipient's marker, settling), with the
  contract under concurrency in its rustdoc (claims atomic under a
  lease, a claim checked on every write, markers created atomically
  before the send and only their runner's, cancels winning or losing
  whole) and `jobs::conformance` its executable form, which `KvJobs`
  and `MemoryJobs` (in memory behind one mutex, independent of
  `KvStore`) pass. The runner's outbound, pacer, failure policy and
  composer are traits too.
