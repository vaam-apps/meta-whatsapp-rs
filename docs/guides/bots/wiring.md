# Bots: the webhook, inbox replies and help

Part of [Bots](../bots.md).

## 5. Wiring it to the webhook

`build` is `async` (the plugins' `setup` run in it):

```rust
Bot::builder()
    .client(client) // replies go out with this client's token
    .pacer(pacer) // replies and read receipts share the number's budget with broadcasts
    .prefixes(["/", "!"]) // `/` is what Meta's command menu sends
    .access(AccessList::new().owner("US.13491208655302741918")) // BSUIDs, not phone numbers
    .cooldown_store(kv, Arc::new(SystemClock)) // shared by every instance on the store
    .middleware(Logging) // kinds and durations, never content
    .middleware(MarkRead::with_typing_indicator())
    .middleware(OnlyOurNumber(number))
    .plugin(Orders)
    .plugin(Admin)
    .help_command() // `/help`, from the commands not hidden
    .build() // async: the plugins' `setup` run here
    .await
```

```rust
let verifier = SignatureVerifier::new(vec![app_secret])?;
let handler = WebhookHandler::builder(verifier, verify_token, Arc::new(bot))
    .dedup(DedupGuard::new(kv)) // Meta retries for 7 days: a retry must not run a command twice
    .build();
handler.check()?; // a blank verify token stops the boot, not Meta's verification
```

Keep the `DedupGuard`: Meta retries for 7 days, and without it a retry
runs the command again.

A failing handler is logged and acknowledged by the default `LogErrors`,
because an error answers `500` and Meta redelivers the whole batch,
repeating every reply already sent in it. The price: a transient failure
(the cooldown store or your `AccessPolicy` unreachable, a Graph 5xx on a
reply) is acknowledged too, and that event is lost but for the log
line. The webhook dead letters ([open question](../../open-questions/webhooks-and-live-updates.md#webhooks-and-live-updates)
30, roadmap item L21a) take only an error a sink classifies as
permanent, and the bot classifies none. An
`ErrorHandler` of your own can keep the event (`ctx.event()`) and return
`Ok`. It gets the context as the bot built it, after the ban check and
the match, before the middleware: the command is known, values a
middleware inserted are not. `PropagateErrors` opts into redelivery for
idempotent handlers (a command with a cooldown is refused on its
redelivery: the cooldown started before the failure).

Replies are free-form messages: Meta accepts them only within 24 hours
of the user's last message (`ErrorKind::CustomerServiceWindowClosed`,
`131047`, logged by `LogErrors`). The message being answered opens that
window, but a redelivery after an outage can arrive days later and still
runs its command: when a stale command must not act, compare the
message's `timestamp` with the clock in the handler (or a middleware),
and reach the user later with a template.

Several merchants' numbers: the default `ClientOutbound` sends with one
token. Implement `Outbound` to look the merchant's token up by business
number (the [token vault](../embedded-signup.md)), after your own tenant
checks, as the [CMS inbox](../cms-inbox.md) does. One outbound shared by
several bots: `BotBuilder::shared_outbound(Arc<dyn Outbound>)`. The
builder's other trait parameters (parser, access, cooldowns, refusals,
errors, middleware, Markdown renderer, help format) accept an `Arc` of an
implementation too; handlers and plugins are registered by value.

## 6. Replies in the CMS inbox

In the CMS, the merchant's inbox should show what the bot answered.
Two pieces, both in the skill's example: an `Outbound` that sends through
`Inbox::send` (which checks the 24-hour window and, under Conversation
Routing, who owns the thread: while another app does, a free-form reply
is refused with `ErrorKind::ThreadOwnedElsewhere`, see
[cms-inbox.md](../cms-inbox/routing.md#conversation-routing-who-owns-the-thread);
and records the sent message), and a sink that records each event in the
inbox before the bot handles it.

```rust
#[async_trait]
impl Outbound for InboxOutbound {
    async fn send(
        &self,
        from: &PhoneNumberId,
        message: &OutboundMessage,
    ) -> meta_whatsapp_rs::Result<SendResponse> {
        // The inbox keys a conversation as the bot addresses it: the
        // group, else the BSUID, else the phone number without `+`.
        let contact = match &message.recipient {
            Recipient::Group(group) => group.to_string(),
            Recipient::User(user) => user.to_string(),
            Recipient::Phone(phone) => phone.trim_start_matches('+').to_owned(),
            _ => return Err(ValidationError::new("recipient", "not a conversation").into()),
        };
        let key = ConversationKey::new(from.clone(), contact); // another number: refused
        self.inbox.send(&key, message.clone()).await
    }

    async fn mark_read(
        &self,
        from: &PhoneNumberId,
        message_id: &MessageId,
        typing_indicator: bool,
    ) -> meta_whatsapp_rs::Result<()> {
        self.receipts
            .mark_read(from, message_id, typing_indicator)
            .await
    }
}
```

```rust
#[async_trait]
impl EventSink<WebhookEvent> for InboxThenBot {
    async fn deliver(&self, event: WebhookEvent) -> Result<(), SinkError> {
        self.inbox.deliver(event.clone()).await?;
        self.bot.deliver(event).await
    }
}
```

Record first, then the bot: `Inbox::send` checks the window against the
stored conversation, so the message being answered must be stored
before the reply. A `FanoutSink` of the `InboxSink` and the bot delivers
to both at once, and a first message's reply could be refused as outside
the window; put a `FanoutSink` around this pair instead, next to the
broadcast sink of the live view (`meta-whatsapp-rs-live-updates`). Read
receipts go through the client (`ClientOutbound::mark_read`): the inbox's
own `Inbox::mark_read` is its unread count, not Meta's receipt.

## 7. Help and Meta's command menu

`.help_command()` adds `/help` ("Show the commands"), generated from the
commands that are not hidden, grouped by category, in the `CategoryHelp`
format (`/name, /alias <usage> — description`), each followed by a line
per subcommand that is not hidden (`/name sub, /name alias <usage> —
description`). The pieces are yours to change:

- `BotBuilder::help_command_with(name, description, formatter)`: another
  name and description (the menu shows the description) and a
  `HelpFormatter` of your own;
- `BotBuilder::default_category`: the section of commands without a
  category (default `DEFAULT_CATEGORY`, "General");
- in a handler, `ctx.commands()` and `ctx.help_sections()` are the bot's
  lists, to write a help entirely your own (`Bot::commands` and
  `Bot::help_sections` outside one).

Meta's slash-command menu (conversational components) is synced from the
same list:

```rust
bot.sync_command_menu(client, number).await // at most 30 commands, each with a description
```

It sends only `commands` (the welcome message and ice breakers stay as
they are); Meta's page calls it "a list of commands to be configured" and
does not say whether a command left out is removed, so send the whole
list each time, as this does. The client's limits are checked
first: at most 30 commands, names of at most 32 characters, descriptions
of 1 to 256. A listed command without a description is an error, not a
silent omission; take a command out with `Command::menu(false)`. A tap in
the menu sends `/name`, so keep `/` among the prefixes: a menu the
bot's parser cannot read that way is an error too. Emoji in names and
descriptions are left to the client's checks.
