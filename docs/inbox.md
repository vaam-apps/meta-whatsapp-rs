# How the CMS inbox works

Part of [meta-whatsapp-rs architecture](architecture.md).

## CMS inbox (`meta_whatsapp_rs::inbox`)

`InboxSink` (an `EventSink<WebhookEvent>`) records inbound messages,
status updates, and coexistence echoes and history into a
`ConversationStore`, and beside them (roadmap L7) the calls and standby
messages that reopen the window, thread ownership under Conversation
Routing, and the links between a customer's identities; `Inbox` (one per
merchant phone number, built with that merchant's token) lists
conversations and history, exposes the 24-hour `CustomerServiceWindow`
and the thread's owner, and sends replies.

- The library knows WABAs and phone numbers, not the integrator's tenants.
  Whoever builds an `Inbox` for a request first checks that the
  authenticated tenant owns that phone number, *before* reading the token
  vault (whose tokens belong to every merchant). The `cms_inbox` and
  `embedded_signup` examples show where: a bearer-token stand-in for the
  CMS's sessions, the tenant taken only from it, and a tenant → phone
  number table.
- Keys: business phone number id + contact, where contact is the BSUID
  when Meta sent one, else the `wa_id`, else (group messages) the group id.
- Replies to a `wa_id` go to `+<wa_id>` (Meta prepends the business
  number's country code to numbers without `+`). `Inbox::send` refuses a
  message not addressed to the conversation's contact.
- Free-form replies outside the window are refused locally
  (`ValidationError::customer_service_window_closed()`, kind
  `CustomerServiceWindowClosed`); templates and Direct Send `utility` and
  `authentication` are exempt (a Direct Send `service` message is not:
  Meta drops it outside the window). The window opens from the latest
  of the recorded inbound messages and the
  conversation's window events: the calls that reopen it on Meta's side
  (`calling/pricing`: the customer's call, answered or not, and the
  customer accepting the business's call) and the customer's messages
  seen in standby, which are never history nor unread
  (`OPEN_QUESTIONS.md` #32, #44). After a handover to this app newer than
  the customer's last recorded message, the window check lets Meta
  decide until that message or 24 hours after the handover
  (`ReplyChecks::trust_handover`): an app without standby copies never
  saw the customer's messages to the previous owner.
  `Inbox::check_reply` runs `reply`'s checks without sending.
- Conversation Routing: `InboxSink` records ownership from the handovers
  (`control_passed`: this app; `control_taken`: another app) and from
  standby copies (another app); a handover names the customer by phone
  number only and is recorded under the key that number leads to (the
  identity links, else a synced contact's BSUID, else the phone number).
  `Inbox::thread_owner` derives the rest at read time: a later message on
  `messages` means this app owns the thread (not a call permission
  reply, which Meta also sends to the Incoming Call primary and the
  standby partners), 24 hours without the customer mean it is idle;
  `Inbox::record_release` and `Inbox::record_thread_owner` record this
  app's own `release`, `pass` and `take`, which no webhook reports to it
  (`Inbox::record_release_of` and `record_thread_owner_of` take the user
  as a `Recipient` and record under `Inbox::conversation_of`, the
  conversation the sink records a handover under; the service's thread
  control routes call them once Meta answered, roadmap M5l2).
  `Inbox::send` refuses a
  service message locally while another app owns the thread
  (`ValidationError::thread_owned_elsewhere()`, kind
  `ThreadOwnedElsewhere`); templates and Direct Send `utility` and
  `authentication` need no ownership. Both local checks are advisory
  (Meta enforces them) and `ReplyChecks` turns each off per inbox: the
  escalation partner's ownership check, and the ownership check of an app
  sharing the number with a Meta Business Agent without routing.
- Every rule is swappable: `InboxSink::with_recording` turns off the
  recording of calls, standby copies, handovers or identity links (you
  record that kind yourself, through the same port methods, reusing the
  public rules `call_window`, `call_key`, `call_status_key`,
  `handover_key`); `Inbox::with_thread_idle_after` sets the idle
  timeout; `ReplyChecks` switches each local check (window, trusted
  handover, owner).
- Identity links: `InboxSink` links a phone number to the BSUID an
  inbound message carries with it, a previous BSUID and the update's
  `wa_id` to the current one (`user_id_update`), and a number change's
  old identity to the new one
  (a `system` message), so that `identities` and an erasure reach every
  key of a customer; never an empty value, one with U+0000, or a value
  to itself.
- Statuses and revokes change only a message of the business number they
  arrived on (`update_status` takes the `phone_number_id`); a revoke also
  only a message of its direction (`ConversationStore::revoke`: a customer
  revokes what they sent, the business what it sent).
- Content never fails a delivery: it is recorded exactly, U+0000
  included, and every adapter stores it (see Adapters). Storage errors
  still do (500, Meta redelivers the batch), as does, on Postgres, U+0000
  in a Meta-assigned id of a live message (`OPEN_QUESTIONS.md` #30: the
  inbox's sink classifies no error as permanent yet, so the dead letters
  of roadmap L21a do not take it; a history item with one is skipped,
  below).
- A storage (or serialization) failure *after* a successful send is
  logged without the message's content, never returned — an error would
  invite a retry that sends twice.
- Revokes mark the original `Deleted` if it was stored for the revoke's
  number and in its direction, whatever conversation key the revoke
  arrived with (a history thread keyed by phone number and a live revoke
  keyed by BSUID can be the same customer's), and keep its text and payload
  for the merchant's records: both the owner's decisions (2026-09-25), the
  first pinned by the conformance suite. A revoke that
  arrives before its message stores a tombstone (kind `revoked`, no
  content, `Deleted`) under the message's id, so the message, live or
  synced, is never stored with the content its sender deleted. The
  tombstone is history only, never in the conversation's summary (no
  latest message, preview, window or unread count, and no summary of its
  own). A media placeholder revoked before its content arrives is never
  filled.
- The coexistence address book (`smb_app_state_sync`, roadmap L8):
  `InboxSink` stores an `add` (also how an edit arrives) as a synced
  contact under `synced_contact_key` (the BSUID, else the phone number
  without `+`, the form conversations are keyed by, also the phone number
  stored) and applies a `remove` under each key it names, so that an
  entry keyed by the phone number before Meta sent the BSUID goes too;
  the store keeps the latest by the change's `metadata.timestamp`, a
  removal kept (key and time) so that an older `add` is refused. A
  change without a timestamp, without a usable id, or with U+0000 in
  one is skipped and logged without content. `Inbox::contacts` and
  `Inbox::contact` read them back; `RecordingSwitches::contacts` turns
  the recording off.
- Coexistence (a merchant who keeps the WhatsApp Business app): echoes
  (`MessageEchoed`, messages the merchant sent from the app) are recorded
  as `Outbound`, status `Sent` (the payload has none), in the customer's
  conversation (BSUID, else `wa_id`/`to` without `+`); an echoed revoke
  deletes the original. Synced history (`HistorySynced`) is recorded
  message by message in its documented direction (`from` = the business
  number → `Outbound` with its `history_context` status; else `Inbound`),
  each with its own device timestamp (bounded by the sink's clock plus 5
  minutes, so a phone with a wrong clock cannot pin a conversation to the
  top), so chunks may arrive in any order and a redelivered one is a no-op
  (ids are stored once); the exception is a revoke in a chunk that arrives
  before the chunk carrying its message, which leaves a tombstone in the
  message's place. Each chunk is one `append_synced` batch (the Postgres
  adapter: one statement), then its revokes: a history webhook can carry
  thousands of messages, and one round trip each could outlast the
  webhook's dedup lease. A declined sync
  (`2593109`) records nothing. One malformed history item never fails the
  delivery: an item without a direction or customer, with U+0000 in an
  id, or that does not parse on its own (when one bad item turned the
  whole value into `WebhookEvent::Unknown`) is skipped and logged by
  position, without content; storage errors still fail it.
  Synced history goes through `ConversationStore::append_synced`: an
  inbound synced message neither moves `last_inbound_at` (Meta opens no
  window for a message sent before onboarding,
  `embedded-signup/onboarding-business-app-users`) nor counts as unread
  (the merchant read it in the app). The media content Meta sends after a
  `media_placeholder` (`history`'s `messages` / `message_echoes`) replaces
  the placeholder's kind, text and payload through
  `ConversationStore::fill_media_placeholder`; the row keeps the thread's
  conversation, direction, status and timestamp. Both are part of the
  executable conformance suite, so every adapter proves them. The Postgres
  adapter needs no schema change: the summary is maintained when a row is
  written, so the difference lives in the write.
