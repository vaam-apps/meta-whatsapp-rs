# Bots: failed sends, reports and cancels

Part of [Bots](../bots.md).

**Failed sends.** A `BroadcastPolicy` decides, from the error's kind
(its code, never its text), given a `SendFailure` (the error, how many
sends to that recipient failed, and whether every recipient gets the
same message); the default is `Backoff`:

| Meta answers | `Backoff` |
| --- | --- |
| `131056`, the pair rate limit (one user messaged too often) | that recipient waits 1, 4, 16, 64 s (the `4^X` schedule of `about-the-platform`); the others go on |
| `130429` throughput, or another `RateLimited` code | retried after 1, 2, 4, 8 s |
| `131057`, the number in maintenance (Meta's throughput upgrade takes it off for up to a minute, `throughput`) | retried every 20 s (`Backoff::MAINTENANCE_RETRY`), so its five sends outlast the minute |
| `131049`, the per-user marketing limit | reported for that recipient, not retried (Meta: wait at least 24 hours before resending) |
| a kind of `Backoff::STOPS`, which holds for the number: the token, a permission, the account, the classification limit, payment, the spam limit (`131048`: Meta's advice is to check the number's quality status), registration, marketing turned off (`131063`) | the run stops: every recipient not sent yet is skipped |
| a kind of `Backoff::CONTENT_STOPS` (the template not found, paused, disabled, or its parameters wrong), for a broadcast of one message (`BroadcastBuilder::content`) | the run stops, since every recipient would get it; with `compose`, reported for that recipient |
| anything else not retryable | reported for that recipient |

Every delay is at most `Backoff::max_delay` (64 s by default, the pair
limit's fourth). `Backoff::stops` and `Backoff::content_stops` replace
the two lists; `Backoff::max_attempts` (5), `Backoff::base_delay` (1 s)
and `Backoff::max_delay` are settings.

The number's pacer slows down on the errors its `SlowDownRule` names
(default `ThrottlingErrors`: the `RateLimited` codes, `131048` and
`131057`), for a broadcast's sends and a paced bot's replies alike: the
`TokenBucket` halves the rate (`TokenBucket::slow_down_factor`), counts
the slow-downs of one second as one (`TokenBucket::slow_down_spacing`,
since every send in flight gets the same error), never goes below one
message a second, and doubles back once per 30 quiet seconds
(`TokenBucket::recovery`) until the rate is whole again.
`TokenBucket::adaptive(false)` turns slow-downs off.

**What is resent.** Whatever the policy says, a recipient is sent again
only when `Error::may_resend` holds: the error proves Meta refused the
send before doing anything (a throttling code on any status, an HTTP
429, or `131057` on a 4xx). It is the library's one rule, the same the
client's own retries follow; a policy can refuse more, never less. A
timeout, a 5xx that is not a throttling refusal, a `131000` (Meta's
"unknown error") or a connection refused is reported as
`SendOutcome::Failed` and never resent, since a duplicate campaign
message is worse than a missing one: when `may_have_been_sent()` is
true, match it with the status webhooks (the callback data) before
sending again. `BroadcastBuilder::client` turns the client's own replays
off (`Client::with_retry(RetryPolicy::NONE)`), so a throttled send is
retried by the broadcast, through the pacer. An outbound of your own
(`BroadcastBuilder::outbound`) must not retry inside a call either, and
must fail a send that may have reached Meta with an error whose
`may_have_been_sent()` is true. `BotBuilder::pacer` does the same for a
bot built with `BotBuilder::client`: its client stops retrying, and the
`PacedOutbound` retries with the client's policy, each retry after its
delay and a slot of its own (`PacedOutbound::retry`).

**The report.** `run` returns a `BroadcastReport`: one
`RecipientReport` per recipient, in order (its `index`, `attempts`, a
`SendOutcome`: `Sent` with Meta's response, `Failed` with the last
error, `Skipped`, or `Duplicate`; and for a recipient skipped while it
waited for a retry, its `last_error`), its counts
(`BroadcastReport::progress`) and how the run ended (`BroadcastEnd`:
completed, cancelled, stopped by the policy, or stopped because the rate
limiter or the report sink failed). For a list too long to keep every
line in memory, `BroadcastBuilder::report_to(sink)` hands each line to a
`ReportSink` as it settles (a `tokio::sync::mpsc::Sender` is one), and
the report keeps the counts only; the run waits for the sink, and a sink
that fails stops it, so nothing is sent whose line would be lost.
`Sent` means Meta accepted the message: a `131049` can also arrive
later, as a `failed` status webhook
(`templates/marketing-templates/per-user-limits`). Meta's daily
messaging limit (unique users per 24 hours per business portfolio,
`messaging-limits`) is Meta's to enforce; nothing here counts it.

**Cancel.** `BroadcastHandle::cancel` starts no send afterwards: a wait
for a slot or a retry ends at once (the slot goes back to the pacer),
sends in flight finish and are reported (abandoning one would leave
unknown whether it went out), and the rest are `Skipped`.
`BroadcastHandle::progress` counts sent, failed, skipped, duplicates and
`BroadcastProgress::remaining` meanwhile. Dropping the `run` future
instead (a `select!` it loses, an aborted task) abandons the sends in
flight and the report: cancel, then let `run` return.

**Not durable.** A run lives in memory: a restart loses it, and the
report is its only record. A broadcast that survives a restart, or a
message sent at a time, is a job (section 10).

**Time** comes from the pacer's `Timer`, a `Clock` that can wait until a
deadline (`Timer::sleep_until`): `SystemClock` sleeps on Tokio; a
`ManualClock` moves forward to the deadline at once and never back, so
a test runs a whole paced broadcast instantly and reads when each send
started, exactly, however many senders share it (`Pacer::with_timer`).
A send takes no time on it: to test slow sends overlapping, implement
`Timer` over Tokio's paused clock (`tokio::time::sleep` under
`#[tokio::test(start_paused = true)]`). A wall clock stepping back
neither pauses the pacer nor puts off a retry.
