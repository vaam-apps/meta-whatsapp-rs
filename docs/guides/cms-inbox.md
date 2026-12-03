# CMS inbox: merchants chat with their customers

**Goal:** each merchant sees their customers' WhatsApp conversations in your
CMS, live, and answers from it with their own number, inside the 24-hour
customer service window.

Example: [`cms_inbox.rs`](../../crates/meta-whatsapp-rs/examples/cms_inbox.rs).
Agent skill: [`meta-whatsapp-rs-cms-inbox`](../../skills/meta-whatsapp-rs-cms-inbox/SKILL.md).
The example refuses to start without `WA_TENANTS` (bearer token → tenant →
phone number ids, a stand-in for your CMS's login and tenant table) and
listens on `127.0.0.1` unless `WA_BIND` names another address; add
`--features axum,postgres` and `DATABASE_URL` (with the same `WA_VAULT_KEY`
and `WA_TENANTS`) to share the vault with the `embedded_signup` example:

```text
TOKEN=$(openssl rand -hex 32)   # the demo tenant's bearer token
WA_TENANTS='{"demo-merchant": {"token": "'"$TOKEN"'", "phone_number_ids": ["<phone number id>"]}}' \
  WA_APP_SECRET=… WA_VERIFY_TOKEN=… cargo run -p meta-whatsapp-rs --example cms_inbox --features axum
curl -H "Authorization: Bearer $TOKEN" http://127.0.0.1:3000/inbox/<phone number id>/conversations
```

```text
Meta ─ POST /webhooks/whatsapp ─► WebhookHandler ─► FanoutSink ─┬─► InboxSink ─► ConversationStore (Postgres)
       (signature, dedup)                                       └─► BroadcastSink ─► SSE ─► merchant's browser
merchant's browser ─ POST /inbox/{number}/reply ─► Inbox::reply ─► Meta, with the merchant's token
                                                                └► ConversationStore (outbound row, `Accepted`)
```

## Prerequisites

- Merchants connected with Embedded Signup, tokens in the `TokenVault`
  ([embedded-signup.md](embedded-signup.md)).
- The webhook endpoint deployed and subscribed to `messages`
  ([webhooks.md](webhooks.md)); also to `calls` (a customer's call reopens
  the reply window, [section 5](cms-inbox/window.md#5-the-24-hour-window-in-the-ui)) and
  `user_id_update` (BSUID changes, [section 8](cms-inbox/erasure.md#8-erasing-a-customer-and-retention)),
  and, where the merchant's account uses Conversation Routing, to
  `messaging_handovers` and `standby`
  ([below](cms-inbox/routing.md#conversation-routing-who-owns-the-thread)).
- **Permissions.** Replies and `messages` need
  `whatsapp_business_messaging`; `calls`, `user_id_update`,
  `messaging_handovers` and `standby` need `whatsapp_business_management`
  (Meta's `webhooks/overview`, "Permissions": the first covers `messages`
  webhooks, the second every other field). Merchants grant both in the
  Embedded Signup popup once your app has Advanced access to both
  ([embedded-signup.md](embedded-signup.md), step 1).
- **Callback overrides.** A per-number or per-WABA alternate callback URL
  (`webhooks/override`, "Supported webhook fields") reroutes `messages`,
  `calls` and `messaging_handovers`, never `standby` or `user_id_update`:
  Meta always sends those two to your app's default callback URL. If the
  inbox's pipeline sits behind an override, the default URL must feed
  the same `InboxSink` and store too, or standby copies (window events
  and ownership) and BSUID changes (identity links) are never recorded,
  with no error anywhere.
- Postgres, feature `postgres` (and `axum` for the router and SSE).

## The parts

The guide is split into pages, in reading order.

- [Storage, pipeline, authentication and history](cms-inbox/setup.md): 1. Storage: Postgres and migrations; 2. Wire the pipeline; 3. Authenticate every inbox route; 4. Conversations and history.
- [The 24-hour window, receipts and live updates](cms-inbox/window.md): 5. The 24-hour window in the UI; 6. Read receipts and typing; 7. Live updates over SSE.
- [Conversation Routing](cms-inbox/routing.md): Conversation Routing: who owns the thread.
- [Erasure, retention and coexistence](cms-inbox/erasure.md): 8. Erasing a customer, and retention; Coexistence: the merchant also uses the WhatsApp Business app.

## Pitfalls

- Mounting the inbox routes without the ownership check: any merchant could
  read or answer any other merchant's customers. Check it before the vault
  is read, not with what the vault returns.
- Keying customers by phone number: the `wa_id` may be absent, and a
  customer's BSUID changes when they change number (`UserIdChanged`); the
  inbox starts a new conversation then and does not merge. `InboxSink`
  records the change as an identity link, so an erasure finds both:
  subscribe to `user_id_update`.
- Sending a reply with the platform's own token instead of the merchant's:
  it comes from the wrong business, or fails.

## Not recorded

Media bytes; a call's details (only the window event it opens); the standby
owner's echoes and receipts; `conversation_context` summaries; every
event other than messages, statuses, echoes, history, the address
book sync (`smb_app_state_sync`: synced contacts since roadmap L8, read
with `Inbox::contacts`), calls, standby copies, handovers and BSUID
changes. Handle those in your own sink if
you need them.
