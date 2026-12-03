# Bots: commands, guards, middleware and plugins

Part of [Bots](../bots.md).

## 1. Commands

A command is a name, aliases, a description and guards around a handler,
an `async` closure over the context (`Ctx`), registered here by a
plugin's `setup` (section 4):

```rust
registrar.command(
    Command::new("status", |ctx: Ctx| async move {
        let Some(order) = ctx.args().get(0) else {
            ctx.reply("Usage: /status <order number>").await?;
            return Ok(());
        };
        // Markdown in, WhatsApp formatting out, split at 4096 characters.
        ctx.reply_markdown(&format!("**Order {order}** has shipped."))
            .await?;
        Ok(())
    })
    .alias("s")
    .usage("<order number>") // shown after the name in the help
    .description("Where is my order?")
    .cooldown(Duration::from_secs(10)) // per user, per business number
    .payload("order_status"), // a reply button or list row with this id runs it too
);
```

- **Syntax.** The default parser (`PrefixParser`) takes `/` or the
  prefixes you give (`.prefixes(["/", "!"])`); the longest matching prefix
  wins. Arguments split on whitespace; `"double quotes"` (and the curly
  quotes phone keyboards type) keep a phrase together.
- **Case.** Names compare as the parser gives them. `PrefixParser`
  lowercases typed and registered names alike; `PrefixParser::ignore_case`
  with `false` keeps them as written. A parser of your own
  (`CommandParser`) decides both through `parse` and `normalize`.
- **Captions.** The caption of an image or a video is read like a text
  (`Trigger::Caption`); the media is in `ctx.message()`. With
  `BotBuilder::commands_from_captions(false)`, a captioned `/name` is a
  plain media message instead, for the listeners.
- **Buttons as commands.** `Command::payload` registers the id of a reply
  button, a list row or a template quick-reply button: tapping it runs the
  command with no arguments (`Trigger::Payload`).
- **Unknown commands.** A `/name` no command has sets
  `ctx.unknown_command()` (the name as the parser read it). With
  `BotBuilder::unknown_command(handler)`, that handler takes it; without
  one, the listeners get it like any text. Answering every unknown name
  is noisy in groups: check `ctx.chat()` first.
- **Replies.** `ctx.reply(text)` quotes the message
  (`messages/contextual-replies`). It goes to the group for a group
  message, else to the sender's business-scoped user id (BSUID), else to
  `+<wa_id>`. That choice is not a trait: to answer someone else or
  without the quote, build an `OutboundMessage` and `ctx.send` it.
  `ctx.react(emoji)` reacts to the message (`messages/reaction-messages`;
  Meta's group page lists no reactions, so one in a group may be
  refused). A sender is keyed the same way (`BotSender::key`): since 2026
  a message may carry no phone number at all. Standby copies, your own
  echoes and synchronized history never run a command, and there is
  nothing to reply to in them.
- **Listeners.** `Listen::Messages` gets every received message no
  command took: reactions, edits, deletions and system notices too, so
  check the content before an automatic answer (else a user's reaction
  to your reply gets a reply of its own). `Listen::message_type("image")`
  narrows to Meta's `type`; `Listen::event("status_updated")` gets other
  events, and a kind not in `WebhookEvent::KINDS` fails `build`.
- **Metadata.** `Command::metadata(key, value)` keeps your own data with
  the command (`CommandInfo::metadata`); the bot never reads it.

### Subcommands and flags

A command can have subcommands, and a command or a subcommand can take
flags (from the skill's example):

```rust
pub fn order_command() -> Command {
    Command::new("order", |ctx: Ctx| async move {
        ctx.reply("Try /order status <order number>").await?;
        Ok(())
    })
    .description("Your orders")
    .subcommand(
        Command::new("status", |ctx: Ctx| async move {
            // The arguments after `status`; a tap on the button carries none.
            let order = ctx
                .args()
                .get(0)
                .map_or("Your last order".to_owned(), |n| format!("Order {n}"));
            let refreshed = if ctx.args().has_flag("refresh") {
                " (refreshed)"
            } else {
                ""
            };
            ctx.reply(format!("{order} has shipped{refreshed}."))
                .await?;
            Ok(())
        })
        .usage("<order number> [--refresh]")
        .flag("refresh") // a mistyped `--refesh` is refused, with the usage
        .cooldown(Duration::from_secs(10)), // its own, apart from `/order`'s
    )
}
```

- **Subcommands.** `/order status 42` runs `status` with `42` as its only
  argument (`ctx.invocation()` names `order` and, in `subcommand`,
  `status`). The subcommand is the first word after the name, typed
  outside quotes, compared like names (case-insensitive by default);
  `/order` alone, `/order 42`, `/order "status"` or `/order 42 status`
  run the parent with every argument, so the parent is where an unknown
  subcommand gets its answer. A subcommand has its own aliases, usage,
  description, payloads, flags, guards and cooldown. The parent's scope
  and owner-only apply to it too (an owner-only `/admin` keeps
  `/admin ban` for owners); its cooldown does not, and a subcommand's
  cooldown is kept under its own key (`order status`, beside `order`'s,
  which is unchanged). One level only: a subcommand with subcommands
  fails `build`. Meta's command menu lists commands, not subcommands.
- **Flags.** A command that declares a flag (`Command::flag`) reads
  flags: `--name` and `--name=value` are then flags, read with
  `ctx.args().has_flag(name)` and `ctx.args().flag(name)` (the last value
  given; `--limit=` is the empty value) or all of them in order with
  `ctx.args().flags()`; `ctx.args().get(i)` counts the positional
  arguments only, and `ctx.args().raw()` is the text as typed. Kept small
  on purpose: no short `-n` (a negative number stays an argument), no
  `--limit 5` (that is the flag `limit` and the argument `5`), names
  compared as typed. A quoted `"--limit=5"` is an argument, and `--`
  alone ends the flags. The value may be quoted (`--note="two words"`).
  An em dash (`—limit=5`) reads as `--`: iPhone keyboards type one for two
  hyphens; an em dash alone is punctuation, an argument.
- **A command without flags reads none.** One that declares no flag
  (and does not take any, below) reads every word as a positional
  argument, as typed: `/say --hi there` runs `say` with `--hi` and
  `there`, so free text keeps its `--` words and is never refused. Each
  command and subcommand has its own set: `/order` declaring `--all`
  does not make `/order cancel` read flags, nor the reverse. To unit-test
  a handler, build its arguments as the command reads them:
  `Args::parse` (no flags) or `Args::parse_with_flags`.
- **Unknown flags are refused.** A command that declares flags and is
  typed with one it does not declare does not run, and `ReplyRefusals`
  answers `Unknown option --x.` with the usage hint and the flags it
  takes (`Refusal::UnknownFlag`): a typo such as `--dryrun` must not run
  the real thing. `Command::pass_unknown_flags` turns that off for one
  command (the flags are handed over in `ctx.args().flags()`; alone, it
  makes a command read flags without declaring any). Write the flags in
  `Command::usage` for the help to show them.

## 2. Guards

The ban is checked first, before the match and the middleware; the
command's own guards run after the middleware, in this order. A refusal
goes to the bot's `Refusals` (by default, `ReplyRefusals`):

| Guard | Declared with | Refusal |
| --- | --- | --- |
| banned sender | `AccessList::ban` (BSUID) or `AccessList::ban_phone` | silent; nothing runs, so no read receipt, typing indicator, command or listener either |
| wrong chat | `Command::group_only`, `Command::private_only` | a short reply |
| not an owner | `Command::owner_only` + `AccessList::owner` | silent |
| a flag it does not declare, on a command that declares flags | `Command::flag` (`Command::pass_unknown_flags` turns it off; a command with no flag reads none, so this never refuses it) | "Unknown option --x.", the usage hint and the flags it takes |
| cooldown running | `Command::cooldown` | "Please wait N s …", once per cooldown |

For a subcommand, the parent's scope and owner-only are checked first,
then the subcommand's own guards. The flag check comes after the owner
check, so a non-owner never learns an owner command's usage.

List owners and bans **by BSUID**: a username adopter arrives without a
phone number, so a ban by phone number alone can be walked around. A
BSUID belongs to one business portfolio (list the parent BSUID for
several) and changes when the user changes phone number, so a ban is a
filter, not a guarantee.

The cooldown is checked last, so a refused attempt starts none. It lives
in the `KvStore` you pass (`.cooldown_store(kv, clock)`, namespace
`wa.bot.cooldown`, keys hashed so no phone number is stored): with
Postgres or Redis, every instance shares it. A user who keeps trying
during a cooldown is told once, not once per attempt: the first refusal
writes a marker (`wa.bot.cooldown.notice`) that ends with the cooldown,
and `Refusal::CoolingDown` says `notify` only for that one. Expired
records are invisible at once; Redis deletes them itself, and with the
memory, Postgres or SQLite store call `purge_expired()` now and then, as for the
other typed stores. Owners, bans and cooldowns are traits
(`AccessPolicy`, `Cooldowns`) when a list in code does not fit.

## 3. Middleware

Code around every event, after the ban and the match, before the
command's guards. `ctx.invocation()` is already set, so a middleware can
act for some commands only; one that does not call `next.run(ctx)` stops
the event:

```rust
#[async_trait]
impl Middleware for OnlyOurNumber {
    async fn handle(&self, ctx: Ctx, next: Next<'_>) -> meta_whatsapp_rs::Result<()> {
        if ctx.phone_number_id() == Some(&self.0) {
            next.run(ctx).await
        } else {
            Ok(()) // another merchant's number: not this bot's business
        }
    }
}
```

Shipped: `Logging` (event kind, message type, duration and error kind;
never content, senders or error text) and `MarkRead` (a read receipt,
`messages/mark-message-as-read`; `MarkRead::with_typing_indicator` also
shows "typing…" (`typing-indicators`), falling back to a plain receipt
when Meta refuses it). `ctx.insert(value)` hands a value to later
middleware and the handler.

## 4. Plugins

A `Plugin` is one feature: a name, a category (its section in the help;
`None` puts it in the bot's default category), a description, `hidden`,
and a `setup` that registers its commands, middleware and listeners. It
must be `Debug`. `Bot::builder().plugin(p)` adds it; `build()` runs the
`setup`s in order.

**No hot reload.** Plugins are compiled in. Rust has no stable ABI, so a
plugin loaded at run time must come from the exact same compiler and
dependency versions or it is undefined behaviour, and loading code at run
time is what an attacker who can write to disk wants. Ship a plugin as a
crate, depend on it, redeploy to change it. `Bot::unload` runs each
plugin's `on_unload` at shutdown; the bot then refuses events
(`SinkError::Closed`) so Meta redelivers them to an instance still
running.
