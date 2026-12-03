# Bots: Markdown replies

Part of [Bots](../bots.md).

## 8. Markdown and rich replies

`ctx.reply_markdown(md)` renders with the bot's `MarkdownRenderer` and
sends one message per part. The default, `markdown::Renderer`, converts
CommonMark to WhatsApp formatting:

| Markdown | WhatsApp |
| --- | --- |
| `**bold**`, headings | `*bold*` |
| `*italic*`, `_italic_` | `_italic_` |
| `~~strike~~` | `~strike~` |
| emphasis inside a word (`foo**bar**baz`) | the text alone: WhatsApp formats no part of a word |
| inline code, code blocks | `` `code` ``, ```` ```block``` ````; code holding a backtick (a block, or a piece of a block cut in two: a fence, or a backtick at an end) goes out as plain text, never a broken fence |
| `> quote` | `> quote` |
| lists | `• item`, `1. item` |
| `[text](../url)`, `![alt](../url)` | `text (url)`, `alt (url)`; only `http`, `https`, `mailto`, `tel` or relative URLs, so a `javascript:` or `data:` one keeps just its text |
| tables | a monospace block: padded columns, else one `header: value` line per cell, else unpadded rows (below) |

A table is laid out as padded columns while a padded row is at most 60
characters wide (`Renderer::table_max_width`: a wider row wraps on a
phone and its columns stop lining up), else as records (a
`header: value` line per non-empty cell, a blank line between rows),
and as either only while that text is at most twice the table's
unpadded rows, or one message, whichever is larger
(`Renderer::table_max_growth`); past both, as the unpadded rows
themselves. Padding a thousand rows to one very wide cell, or repeating
a long header on every record, would otherwise turn a few kilobytes of
Markdown into thousands of messages, each a billable send.

Messages are cut between blocks (paragraphs, list items, code blocks,
tables); a code block that fits in a message is never cut, and only a
block longer than a whole message is split inside. Meta's limit is 4096
characters (the client's `TEXT_BODY_MAX_CHARS`) and does not say which
unit it counts, so parts are measured in UTF-16 code units, never fewer
than the characters the client counts: a part fits under either reading,
and emoji-dense text makes more, shorter parts. `Renderer::max_chars`
lowers the limit, never above 4096.

Text is left as written (`NoEscape`, the default), so what a reader
copies from a reply (an email address, a coupon code, a `/command`, a
`www.` link) is what you wrote. Meta documents no escape syntax for
WhatsApp text, so a literal `*`, `_` or `~` can still format there.
`WordJoinerEscape` is the opt-in alternative: an invisible U+2060 WORD
JOINER on each side of such a character keeps it from formatting, but it
is copied along with the text (a copied `john_doe@example.com` or
`/add_item` no longer works) and cuts WhatsApp's link detection short.
Choose with `Renderer::escape`, and set the renderer with
`.markdown(renderer)` on the builder; for other rules (another heading
or table style), implement `MarkdownRenderer` and pass that.

### Rich replies

`ctx.reply_rich(&reply)` sends a `RichReply`: Markdown and a few typed
parts, in the order given, each as the message Meta documents for it
(from the skill's `order_command`):

```rust
// Markdown, then reply buttons on its last message (a list from 4 to 10).
let reply = RichReply::new()
    .markdown("Try /order status <order number>, or tap:")
    .suggestions([Suggestion::command("order status", "Last order")]);
ctx.reply_rich(&reply).await?; // checked whole, then one message per part
```

| Part | Sent as |
| --- | --- |
| `.markdown(md)` | text messages, through the renderer above |
| `.image(url)`, `.image_with_caption(url, caption)` | an image message by link (`messages/image-messages`) |
| `.suggestions([..])`, 1 to 3 | reply buttons (`messages/interactive-reply-buttons-messages`) |
| `.suggestions([..])`, 4 to 10 | a list of one section (`messages/interactive-list-messages`), its button and section titled `Options` unless `.list_button(label)` says otherwise |
| `.products(cards)` | a product carousel of 2 to 10 `ProductCard`s from one catalog (`catalogs/interactive-product-carousel-messages`) |

- **Bodies.** Buttons, lists and carousels need a body: theirs is the
  last message of the Markdown part right before them, sent as their
  body rather than as a text of its own (cut first when it is longer
  than the body allows: 1024 characters for buttons and carousels, 4096
  for a list, counted as the renderer counts, in UTF-16 units; cut as
  `markdown::split` cuts, at blank lines, then lines, then words, the
  pieces before the last sent as text first). With no Markdown part
  right before them, the reply is refused; to ask a separate question,
  make it that part
  (`.markdown(answer).markdown("Anything else?").suggestions(..)`).
- **Taps.** `Suggestion::new(id, title)` sends `id` as is.
  `Suggestion::command("order status", title)` sends that command's
  first `Command::payload`, so the tap runs it (with no arguments: a
  tap carries none); a command with no payload is refused when the
  reply is built. `.description(..)` shows in a list only. A suggestion
  may name a hidden or owner-only command: the user sees only its title,
  and the tap passes the command's guards like a typed command.
- **Images.** The link must pass the renderer's URL rule (no
  `javascript:`, `data:` or other scheme) and be what Meta can fetch:
  an absolute `http` or `https` URL with a host, so no relative,
  `mailto:` or `tel:` link either, and no user name or password
  (`https://user:pass@…`, which would be sent to Meta). Meta's page
  does not refuse `http`; prefer `https`. The refusal does not repeat
  the URL (a signed URL is a secret).
- **Nothing partial on a bad part.** Every message is built and checked
  by the client's own validation (`OutboundMessage::validate`) before the
  first is sent: more than 10 suggestions, a button title over 20
  characters, a row title over 24, one card or eleven, a refused image
  URL, and nothing goes out.
- **A failed send stops the reply.** The parts go out one by one; when
  one fails, the rest are not sent, and the error is an `Error::Step`
  naming it (`rich::STEP_TEXT`, `STEP_IMAGE`, `STEP_BUTTONS`,
  `STEP_LIST`, `STEP_PRODUCTS`). The earlier parts were sent and are
  never resent (sends are not idempotent; `Error::may_have_been_sent`
  says whether the failed one may have gone out).
- Meta's group messaging page lists text, media and template messages
  only: buttons, lists and carousels sent to a group may be refused.
  `RichReply::to_messages` builds the messages without sending them.
