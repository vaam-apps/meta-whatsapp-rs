# Bots: jobs, retention and testing

Part of [Bots](../bots.md).

## 10. Scheduled and durable jobs

A `Job` is one message or a broadcast from one number, due at a time:
a `JobStore` keeps it (by default `KvJobs`, in your `KvStore`:
namespaces `wa.bot.jobs*`, no new port), and a `JobRunner` in each
replica sends it when due. Nothing
about the message is stored but your JSON payload: the runner's composer
makes each recipient's message from the job when it sends, so give every
replica, and every release after a restart, the same composer.

```rust
let jobs = KvJobs::new(kv, Arc::new(SystemClock));
let at = time::OffsetDateTime::now_utc() + Duration::from_secs(3600);
jobs.schedule(
    Job::new(JobId::new("spring-sale")?, PhoneNumberId::new("106540352242922")?, at)
        .to([Recipient::user("US.13491208655302741918")])
        .payload(json!({"template": "spring_sale", "language": "en_US"})),
)
.await?;

// In every replica: the same composer, a runner id of its own.
let runner = JobRunner::builder(jobs.clone())
    .client(client)
    .pacer(Pacer::default())
    .compose(|job, to| {
        let name = job.payload["template"].as_str().unwrap_or_default();
        let language = job.payload["language"].as_str().unwrap_or("en_US");
        Ok(OutboundMessage::template(to.clone(), TemplateMessage::new(name, language)))
    })
    .runner_id("replica-1")
    .build()?;
runner
    .run_until(Duration::from_secs(10), std::future::pending())
    .await;
```

(The snippet is the `jobs` module's rustdoc example, which the gate
compiles; `schedule`, `cancel`, `rerun`, `get` and `observe` are the
`JobStore` trait's, so bring it into scope: `use
meta_whatsapp_rs::bot::JobStore`.) A job's id is yours (a campaign's name, an order's reminder):
scheduling the same job again, after an error or a crash, is safe; a
different job under a used id is refused. Its recipients are kept each
person once, by the broadcast's rule.

**How a job runs.** `JobRunner::tick` asks the store for the jobs due
(`JobStore::claim_due`; `KvJobs` reads its due index from the oldest
minute still to read up to now), and for each:

1. claims it atomically (`KvJobs`: by compare-and-swap), with a lease naming the runner
   (`JobRunnerBuilder::lease`, 2 minutes by default, renewed before a
   send when half is gone): of two replicas that read the same job, one
   claim succeeds; a replica that crashes holds the job until its lease
   expires, then any replica resumes it;
2. skips every recipient already marked for this run (an unreadable
   marker counts as an outcome unknown), and every one Meta refused with
   `131049` in the last 24 hours (below), renewing the lease as it reads
   them;
3. sends to the others through a paced `Broadcast` (its pacer, its
   `BroadcastPolicy`, its retries only when `Error::may_resend` holds;
   a pacer over a `KvRateLimiter` shares the number's budget across
   replicas, as for any broadcast),
   each send after a check that the job is still the runner's and not
   cancelled, and after the recipient's marker is created
   (`JobStore::mark_sending`; `put_if_absent` in `KvJobs`): another
   runner never sends to them too. With the
   marker in place the job is read once more, and a cancel or a re-run
   that landed meanwhile gets no request;
4. settles it: done when every recipient is marked or skipped; when
   some are provably unsent (a throttled send out of retries, a stop,
   the rate limiter or the store failing), the job is due again later,
   with backoff (`JobRunnerBuilder::retries`, `JobRunnerBuilder::retry_delay`:
   5 retries from 30 s, doubling to 30 min), and stopped after the last
   (`JobState::Stopped`, `JobSummary::unsent`).

**At most once, not exactly once.** The marker says "sending" before
the request, then sent (with the message id), failed (Meta refused it),
or unknown (a timeout, a 5xx: it may have gone out). A runner that
crashes mid-send leaves "sending", which whoever resumes the job reads
as unknown: it is never sent again (`JobSummary::unknown`; reconcile
with the status webhooks), and neither is a timed-out send. A crash
after the marker but before the request left is read the same way:
that recipient is never sent. A store that fails fails closed: no send
without a claim and a marker. Leases are read against each replica's
clock: one whose clock runs ahead, or a replica paused past its lease,
sees the job taken over, which costs a pass but never a duplicate (the
marker decides who sends to whom).

**Cancel and re-run.** `JobStore::cancel` moves a pending or running job
to cancelled; a runner running it stops before its next send (a send
already past its second check, its marker in place, goes out). `JobStore::rerun` runs a settled job
again at a time: a new run, everyone sent to again, except the
recipients marked limited. `JobStore::get` reads a job: its state, run,
retries, recipients, payload and, once settled, its `JobSummary`.

**The per-user marketing limit.** Meta may accept a marketing message
and fail it later with `131049`, in a status webhook; resending within
24 hours only fails again (`templates/marketing-templates/per-user-limits`).
The runner keeps each message's id for 7 days (`KvJobs::message_ttl`).
Hand status webhooks to `JobStore::observe`, or wire `KvJobs::feedback` in
as a listener (`.listen(Listen::event("status_updated"), jobs.feedback())`)
or as a sink next to the bot: a `131049` for a message a job sent marks
that recipient for 24 hours from its arrival, and a re-run of that job
skips them (`JobSummary::limited`) and sends everyone else. A `131049`
the send itself returns marks them too. The mark is per job: another
job may still send to them.

**Retention.** Settled jobs, markers and index pages expire after 30
days (`KvJobs::retention`); a pending or running job never does. Resume
a job within that time, or its recipients are sent again. **A job left
unrun for 30 days after its due time** (no runner all that time) **is
no longer found**: its index pages have expired, and its record stays
pending, never sent. A due time already past is due now: the job is
indexed under the current minute (its 30 days count from then). With
the memory, Postgres or SQLite store, call `purge_expired` now and then; on
Redis, run `maxmemory-policy noeviction` (an evicted marker is a
recipient sent again, an evicted index page a job never found).

**Stable names.** The five namespaces, their keys and their records are
stable identifiers once released, pending the owner's confirmation
([architecture.md](../../stable-identifiers.md#stable-identifiers)).

**A job store of your own.** The runner reaches its jobs only through
the `JobStore` trait, so a queue you already run (a table, a broker)
can keep them instead of `KvJobs`: implement it and pass the job suite,
`meta_whatsapp_rs::bot::jobs::conformance::run`, which `KvJobs` and
`MemoryJobs` pass too. The trait's rustdoc is the contract under
concurrency: a claim is one atomic step (of two runners, one claims;
nobody claims a job whose lease holds, or a settled one), and every
later write of the claim checks it still holds the job; a recipient's
marker is created atomically and durably before the send, completed or
removed only by its runner, and a "sending" nobody completed reads as
an outcome unknown; a cancel wins or loses whole against a claim, a
settle or a retry; the `131049` skip is per job; each job is handed to
the runner once a call, with no lock held while it sends. The suite
races runners at every call they make to the store and runs another
runner at chosen points (mid-send, between the check and the marker),
on a `ManualClock` the store must read its time from. It cannot reach
two threads inside one call: test that with runners on a
multi-threaded runtime, as `crates/meta-whatsapp-bot/tests/jobs.rs`
does. Give the runner your store with `JobRunner::builder` (or
`JobRunner::builder_shared` for an `Arc<dyn JobStore>`), and wire
`JobFeedback::new(store)` for the `131049`s.

`MemoryJobs` keeps jobs in this process behind one mutex, for tests and
for a single process whose jobs need not survive a restart: nothing
expires but the `131049` skips and the message ids.

## 11. Retention and auto-delete

The bot keeps no history of its own: the chats it answers are in the
`ConversationStore` your inbox records them in (`InboxSink`, section 6).
A `RetentionPolicy` deletes from it by age, by a cap per chat, or both,
with the store's own operations, so the store's rules hold (and the
store's own `with_retention` need not be set):

```rust,ignore
use std::time::Duration;
use meta_whatsapp_rs::bot::retention::{RetentionPolicy, RetentionSweeper};

let policy = RetentionPolicy::default()
    .max_age(Duration::from_hours(24 * 30)) // 30 days
    .max_messages_per_chat(500);
let sweeper = RetentionSweeper::new(store, policy) // Arc<dyn ConversationStore>
    .number(phone_number_id)                     // this bot's number(s) only
    .every(Duration::from_hours(1));
tokio::spawn(async move { sweeper.run(shutdown_signal).await });
```

(Not from the skill's example: the rustdoc of
`meta_whatsapp_rs::bot::retention` has a compiled one like it.)

- **By age** (`max_age`): `ConversationStore::purge_before` at
  `now - max_age`: messages older than the cutoff (one exactly at it
  stays), window events, ownership records and contact removals before
  it, and the summary of a chat whose latest message went, so the chat
  leaves the inbox list too.
- **By a cap per chat** (`max_messages_per_chat`):
  `ConversationStore::trim_conversations`: each chat keeps its newest `n`
  rows by `(timestamp, id)`, the order the history pages in. Every row
  counts: messages of both directions, synced history, a revoke's
  tombstone, and a group message an erasure redacted. A chat whose newest
  `n` rows are all tombstones, or a cap of 0 (no history at all), loses
  its summary, and with it the customer service window it holds, open
  or not: `Inbox::reply` refuses free-form content (templates still go)
  until the customer's next message (with a cap of 0, in every chat,
  after each sweep). Any other chat keeps its summary as it was (the unread
  count may count deleted messages until `mark_read`).
- Either way, synced contacts and the links between a person's
  identities stay (design D35: a later erasure follows them), and a
  deleted message's id is free again. A group is a chat like the others:
  its oldest rows go whoever sent them; what an erasure redacted there
  stays redacted until it is old enough to go. Retention is not erasure:
  to delete one person, use `Inbox::erase_all` (cms-inbox.md).
- **Once or on a schedule.** `RetentionPolicy::apply(store, number, now)`
  sweeps once, at the time you give (from your own housekeeping);
  `RetentionSweeper::sweep` once at its timer's time; `run` sweeps at once
  and then every `every` (an hour by default) until its stop future
  completes, logging a failed sweep (never a message) and trying again
  next time. The age is applied first, then the cap.
- **Scope.** Give the sweeper your bot's numbers (`number`, once each)
  on a store other tenants use too: without one it sweeps every number
  in the store with one policy.
- **Replicas.** Several may each run a sweeper on one store: the sweeps
  delete the same rows and stay correct (on Postgres, trims and purges
  take turns under one lock), only redundant. An append at the same time
  is never lost to a trim, and keeps its summary; a message older than
  what a trim keeps, recorded while it runs (a late history chunk), may
  stay over the cap until the next sweep.
- **Time** comes from the sweeper's `Timer` (`SystemClock` by default):
  on a `ManualClock`, `run` moves forward an interval at a time without
  waiting, so a test reads exactly which sweep deleted what.

Which retention you need is your privacy obligations' call (design D10):
the default policy keeps everything, and nothing deletes until you apply
one.

## 12. Testing

Build the bot on a client with a `ScriptedTransport` (feature `testing`)
and deliver events parsed from Meta's documented payloads; assert the
exact requests (see the skill's example and
[`meta-whatsapp-rs-testing`](../../../skills/meta-whatsapp-rs-testing/SKILL.md)).
Or implement `Outbound` to record what the bot sends. A bot or broadcast
with a pacer on a `ManualClock` never waits for real. For jobs, give the
`MemoryKvStore` (`with_clock`), the `KvJobs` and the pacer one
`ManualClock` (or a `MemoryJobs` and the pacer) and call
`JobRunner::tick` yourself; a restart is a new `KvJobs` and runner on
the same store.

A handler is a function of its context, so it can be tested without a
bot: `Ctx::new(event, outbound, renderer)`, then
`.with_invocation(Invocation::new(name, trigger, args))` for a command
(`args` from `Args::parse`, or `Args::parse_with_flags` for a command that
reads flags; `.with_subcommand(sub)` for a subcommand), and
`.with_pacer(pacer)` for one that uses `Ctx::pacer`, and call it.
