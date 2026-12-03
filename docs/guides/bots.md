# Bots

**Goal:** a WhatsApp number that answers commands (`/status 1234`), taps
on reply buttons and list rows, and free text, with formatted replies
(images, reply buttons, lists and product carousels among them);
built from plugins, one feature each, on the webhook endpoint you already
run; that sends one message to many customers at the pace Meta
allows (section 9); that sends at a time, surviving a restart
(section 10); and that deletes the stored chat history by age and by a
cap per chat (section 11).

Crate: `meta-whatsapp-bot`, re-exported as `meta_whatsapp_rs::bot`
(feature `bot`, off by default; `full` includes it). Agent skill:
[`meta-whatsapp-rs-bot`](../../skills/meta-whatsapp-rs-bot/SKILL.md), whose
[`examples/bot.rs`](../../skills/meta-whatsapp-rs-bot/examples/bot.rs) is
compiled and tested by the gate; the snippets below are copied from it
(the copies are not checked: on doubt, the example wins).

Each event goes through these steps, in this order:

```text
WebhookHandler ─► DedupGuard ─► Bot (an EventSink<WebhookEvent>)
  1. ban:    a received message from a banned sender stops here; nothing below runs
  2. match:  `/name [sub] args` (or an image or video caption), or a tapped button /
             list row whose id is a payload → ctx.invocation();
             a `/name` no command has → ctx.unknown_command()
  3. middleware, in registration order (any may stop the event; they see the match)
  4. the command's guards: scope → owner → flags → cooldown → its handler
     (a subcommand: its parent's scope and owner first);
     else the unknown-command handler, if any; else the listeners
```

Coming from Zaileys: there, middleware runs for commands only, after
their guards; here it runs for every event (the listeners' too), after
the ban and the match and before the command's own guards.

```toml
[dependencies]
meta-whatsapp-rs = { git = "https://github.com/vaam-apps/meta-whatsapp-rs", rev = "<commit>", features = ["axum", "bot"] }
```

The async extension points (`Outbound`, `Middleware`, `Plugin`,
`AccessPolicy`, `Cooldowns`, `Refusals`, `ErrorHandler`, `RateLimiter`,
`Timer`, `ReportSink`) are `#[async_trait]` traits. The attribute is re-exported as
`meta_whatsapp_rs::bot::async_trait`, so you need no `async-trait`
dependency of your own (write `#[async_trait]` on the `impl`: a native
`async fn` there does not match the trait).

## The parts

The guide is split into pages, in reading order.

- [Commands, guards, middleware and plugins](bots/commands.md): 1. Commands; 2. Guards; 3. Middleware; 4. Plugins.
- [The webhook, inbox replies and help](bots/wiring.md): 5. Wiring it to the webhook; 6. Replies in the CMS inbox; 7. Help and Meta's command menu.
- [Markdown and rich replies](bots/markdown.md): 8. Markdown and rich replies.
- [Paced broadcasts](bots/broadcasts.md): 9. Paced broadcasts.
- [Paced broadcasts: failed sends, reports and cancels](bots/broadcast-results.md)
- [Jobs, retention and testing](bots/jobs.md): 10. Scheduled and durable jobs; 11. Retention and auto-delete; 12. Testing.

## Not here yet

Recurring schedules (a job runs once, then again only when re-run). A rich reply's
image goes by link only (an uploaded media id: build the message and use
`Ctx::send`), and Markdown's own `![alt](url)` stays text (`alt (url)`):
images are their own part. Subcommands nest one level, and flags have no
short or space-separated form (section 1). Conversation state and
multi-step forms are yours: keep them in your store, keyed by
`BotSender::key`.
