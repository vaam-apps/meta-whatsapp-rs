# Bots: paced broadcasts

Part of [Bots](../bots.md).

## 9. Paced broadcasts

A campaign, an order-status sweep, a notice to every customer: one
message to many recipients from one business number, sent no faster than
the rate you give the number (below Meta's, see the headroom below),
with progress, a cancel, retries and a report per recipient.

```rust
let broadcast = Broadcast::builder(number)
    .to(customers)
    .compose(|to: &Recipient| {
        let template = TemplateMessage::new("spring_sale", "en_US"); // outside the 24-hour window
        Ok(OutboundMessage::template(to.clone(), template).callback_data("spring-sale"))
    })
    .client(client)
    .pacer(pacer) // the same one as the bot's: one budget per number
    .build()?;
let handle = broadcast.handle(); // progress() and cancel(), from another task
let report = broadcast.run().await; // spawn it to do something else meanwhile
```

`BroadcastBuilder::content` sends every recipient the same content;
`BroadcastBuilder::compose` builds each one's message (their name in the
template, a `biz_opaque_callback_data` to match the status webhooks). A
message composed for someone else, or a compose error, fails that
recipient without a send.

**Each person once.** A person listed twice gets one message: every send
is billed, and a duplicate marketing message harms the merchant. The same
person is the same phone number compared by its digits (`+1 650-555-1234`
and `16505551234`), the same business-scoped user id, the same group, or
a phone number and a user id that one `Recipient::PhoneAndUser` carried
together. The repeat's line is `SendOutcome::Duplicate`, naming the
first listing; `BroadcastBuilder::dedupe(false)` sends the list as given.

**The pace.** Meta's throughput (`throughput`) is per registered
business number: 80 messages a second by default (`Rate::DEFAULT`),
1,000 once Meta upgrades the number (`Rate::HIGHER_THROUGHPUT`), 20 for
a number also used in the WhatsApp Business app (`Rate::BUSINESS_APP`).
The default `RateLimiter`, `TokenBucket`, gives each number its rate
(`TokenBucket::rate_for` for the ones that differ) and spaces the sends
evenly, so no one-second window holds more than the rate
(`TokenBucket::burst` lets a few go at once after a quiet spell, and so
up to `burst - 1` more than the rate in some one-second window). Meta
documents no mapping from a number's reported throughput level to a
rate, so set the rate yourself, and change it while running with
`TokenBucket::set_rate` on a bucket you keep behind an `Arc`
(`Pacer::shared`): for a number Meta upgrades (a
`phone_number_quality_update` webhook, `ThroughputUpgrade`) or a
merchant's number onboarded meanwhile.

```rust
pub fn shared_pacer(upgraded: PhoneNumberId) -> Pacer {
    Pacer::new(TokenBucket::new(Rate::DEFAULT).rate_for(upgraded, Rate::HIGHER_THROUGHPUT))
}
```

**Throughput upgrades, followed** (opt-in, off by default). Meta
upgrades an eligible number to 1,000 messages a second by itself, then
sends a `phone_number_quality_update` webhook whose `event` is
`THROUGHPUT_UPGRADE` (`throughput`, "Higher throughput"). A
`ThroughputUpgrades` hears it and raises that number's rate in the
limiter you give it to `Rate::HIGHER_THROUGHPUT` (`RateLimiter::raise_rate`:
a `TokenBucket` in this process, a `KvRateLimiter` for every replica),
so its next sends go 1 ms apart instead of 12.5 ms (the first of them
still waits out the 12.5 ms the last send before the upgrade booked).
Give it to the bot with
`BotBuilder::follow_throughput_upgrades` (a listener of
`phone_number_quality_updated`, after the middleware like any listener),
or, in a process without a bot, deliver events to it: it is an
`EventSink<WebhookEvent>`, to put next to your sink in a `FanoutSink`.
Without either, no webhook changes a rate.

```rust
pub fn following_upgrades(
    waba: WabaId,
    display_phone_number: &str,
    number: PhoneNumberId,
) -> meta_whatsapp_rs::Result<(Pacer, ThroughputUpgrades)> {
    let bucket = Arc::new(TokenBucket::new(Rate::DEFAULT)); // kept, to raise a rate while running
    let numbers = KnownNumbers::new().number(waba, display_phone_number, number)?; // digits compared
    let upgrades = ThroughputUpgrades::new(bucket.clone(), numbers); // in memory: record upgrades yourself
    Ok((Pacer::shared(bucket), upgrades)) // `BotBuilder::follow_throughput_upgrades(upgrades)`
}
```

- **Which number.** The webhook carries the WABA (the entry's `id`) and
  the number's `display_phone_number`, never its phone number id, which
  is what the pacer keys on. A `NumberDirectory` says which id it is.
  The default, `KnownNumbers`, holds the numbers you register by WABA
  and display number, and compares display numbers by their digits
  (`+1 555-078-3881`, as the phone numbers API may show it, is the
  webhook's `15550783881`); register each with its country code, as
  the webhook shows it (`555-078-3881` is not `15550783881`). An upgrade
  for a number it does not know changes nothing and is logged as a
  warning, naming no number. Add numbers while running
  with `KnownNumbers::insert` on one you share behind an `Arc`
  (`ThroughputUpgrades::shared`), or implement `NumberDirectory` over
  your own store.
- **Only the upgrade.** `ONBOARDING`, `FLAGGED` and any value Meta adds
  later change no rate (logged at debug level): Meta documents no
  downgrade event, and no mapping from a throughput level to a rate. An
  upgrade never lowers a rate: a number already at or above it keeps its
  own, and an upgrade heard twice changes nothing.
- **Headroom.** `ThroughputUpgrades::rate` sets the rate an upgrade
  gives (`Rate::per_second(800)` leaves a fifth for inbound messages,
  see below).
- **Where the rate is kept.** With a `TokenBucket` it lives in the
  bucket: a restart, or a replica the webhook did not reach, is back at
  the configured rate, and Meta sends the webhook once per upgrade. With
  a `KvRateLimiter` (below) it is in the number's record, for every
  replica on the store, and survives restarts until the record expires
  (`KvRateLimiter::idle_expiry`, 24 hours after the number's last slot by
  default). To keep it longer, store the number yourself
  (`ThroughputUpgrades::observe` returns it, called from a listener or
  sink of your own) and set it at startup with `TokenBucket::rate_for`
  or `KvRateLimiter::rate_for`. A limiter whose store fails raises
  nothing, and the error goes where a failed directory's goes.
- **What else loses an upgrade**, which Meta does not send again. As
  the bot's listener it runs after the middleware: a middleware that
  stops the event (one ignoring everything outside business hours, or
  everything but messages) stops the upgrade too, so let events without
  a message through, or deliver to the `ThroughputUpgrades` as a sink
  next to the bot. A `NumberDirectory` that fails changes no rate: as a
  sink that is `SinkError::Delivery` (the webhook answers `500`, Meta
  redelivers for up to 7 days), as the bot's listener it goes to the
  `ErrorHandler`, whose default, `LogErrors`, logs and acknowledges it,
  losing the upgrade (`PropagateErrors` has it redelivered; following an
  upgrade twice is harmless). A directory answers `Ok(None)`, not an
  error, for a number that is not its own.
- **Concurrency.** At 1,000 a second a broadcast's concurrency is what
  caps it (below): raise `BroadcastBuilder::concurrency` for the
  upgraded number.

- **Headroom for inbound messages.** Meta's throughput is "inclusive of
  inbound and outbound messages and all message types", and a pacer
  counts only what this process sends. A campaign that draws replies
  shares the number's rate with them: pace below it by the inbound
  traffic you expect (at 80 a second and one reply for every four
  messages, `Rate::per_second(64)`).
- **One `Pacer` per process**, shared by every broadcast
  (`BroadcastBuilder::pacer`) and by the bot (`BotBuilder::pacer`, which
  puts its outbound in a `PacedOutbound`: replies, refusals, read
  receipts and typing indicators wait for a slot too; a handler reaches
  the pacer with `Ctx::pacer`). Two pacers give one number two budgets.
  A reply waits behind at most a broadcast's concurrency in slots, and a
  cancelled broadcast hands its waiting slots back
  (`RateLimiter::release`).
- **Group operations** go through the same budget through
  `PacedGroups::new(client.groups(number), pacer)` and its `group(id)`
  (a `PacedGroup`): each of the client's group calls, after a slot of the
  number. Meta documents no rate for group operations; this is a choice,
  and the client's own calls are not paced by themselves.
  `Pacer::acquire(&number)` paces any other call. Every call costs one
  slot (`SlotRequest::cost`): Meta documents no lower cost for a read
  receipt or a typing indicator.
- **Several replicas** with a `TokenBucket` each count their own sends:
  two replicas at 80 a second send 160. Give each its share of the rate
  (`Rate::per_second`), or pace every replica with a `KvRateLimiter`
  over the `KvStore` they share (Redis, Postgres; opt-in):
  `Pacer::new(KvRateLimiter::new(kv, Rate::DEFAULT))`. Each number's
  schedule is then a record in the store (namespace `wa.bot.pacer`,
  `PACER_NAMESPACE`, the key a SHA-256 of the phone number id), booked
  by `compare_and_swap` on the version read, so the replicas book from
  one budget; a slow-down and a raised rate are shared too, and a raised
  rate is never lowered. What to know:
  - **Configure every replica alike**: the rates
    (`KvRateLimiter::rate_for`, `KvRateLimiter::set_rate`) and settings
    are each replica's, the schedule is shared. A number's rate is the
    higher of its configured one and the one raised in the store.
  - **Clocks.** Each replica books by its own clock against the shared
    schedule, so their clocks must be synchronized (NTP). Two replicas
    whose clocks differ by a skew may start two sends up to that skew
    closer than the rate spaces them: a one-second window can hold up to
    `⌈skew × rate⌉` more (at 80 a second, one more per 12.5 ms of skew),
    and a store round trip counts the same way. Pace below Meta's rate
    by that headroom. The schedule never moves back: a replica whose
    clock is behind waits longer, never sends early; one whose clock
    jumped ahead books slots everyone then waits for (delete the
    number's record, `KvRateLimiter::store_key`, to drop them).
  - **Contention.** A booking that loses the swap reads again after a
    backoff (1 ms doubling to 64 ms, jittered), 8 times at most
    (`KvRateLimiter::contention`), then fails with `StorageError::Busy`.
    One key takes a read and a swap per booking: about one booking per
    two store round trips, so 1,000 a second needs a store answering
    well within half a millisecond.
  - **Failures fail closed.** A store that fails, contention past the
    bound, or a record of a version this release cannot read fails the
    booking: nothing is sent (a broadcast ends
    `BroadcastEnd::LimiterFailed`, a `PacedOutbound` fails the call
    before sending). It never falls back to a budget of its own.
  - **Expiry.** A record expires `KvRateLimiter::idle_expiry` (24 hours)
    after its last slot, and its raised rate with it, silently. Redis
    drops it; with the memory, Postgres or SQLite store, call `purge_expired`
    now and then.
  - **Resetting a number**: delete its record
    (`kv.delete(&KvRateLimiter::store_key(&number))`). It is the remedy
    for a record this release cannot read (never overwritten: the
    number sends nothing until it expires or is deleted), for slots a
    clock stepped forward booked, and for a raised rate to lower
    (nothing else lowers it). It drops the slots booked too: those
    waiting still start when booked and new ones from now, so for the
    schedule's length the number can send up to twice its rate.
  - A slot given back (`RateLimiter::release`) is reused only while no
    replica booked after it.

  Another shared limiter (a Redis script, a row in a database) implements
  `RateLimiter` (`RateLimiter::reserve` books a slot and returns the
  wait, `RateLimiter::release` takes an unused one back,
  `RateLimiter::slow_down` hears Meta's throttling,
  `RateLimiter::raise_rate` takes an upgrade).
- **Concurrency.** Up to `BroadcastBuilder::concurrency` sends (default
  32) are in flight at once, so the rate is reached when each send
  takes a while: about the rate times a send's duration. On a number at
  `Rate::HIGHER_THROUGHPUT` the default caps it: 32 sends of 400 ms each
  make 80 a second, so raise it to about 400.
- Don't give a broadcast a `PacedOutbound`: it paces its own sends, and
  each would take two slots.
- **Zero** where it means nothing is a `ConfigError` when given:
  `Rate::per_second(0)`, `TokenBucket::burst(0)`,
  `TokenBucket::recovery` of zero, a `TokenBucket::slow_down_factor`
  below two (and the same settings of `KvRateLimiter`, with its
  `KvRateLimiter::idle_expiry` of zero and `KvRateLimiter::contention`
  with zero attempts or a zero delay), `Backoff::max_attempts(0)`, and a
  concurrency of zero at `BroadcastBuilder::build`.
