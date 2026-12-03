# Embedded Signup and the WhatsApp Business app

Part of [Embedded Signup: merchants connect their own number](../embedded-signup.md).

## Coexistence (merchants keeping the WhatsApp Business app)

Launch with `LaunchOptions::new(id).coexistence()`. The flow finishes with
`FinishKind::WhatsappBusinessAppOnboarding` and only a WABA id; do not add a
PIN (the number is already registered; validation refuses it). Subscribe
your Meta app to `history`, `smb_app_state_sync` and `smb_message_echoes`.

Meta allows the contacts sync and the history sync once each per number,
within 24 hours of onboarding; after that only offboarding and a new
signup recover them. So `onboard` requests both itself, as its last two
steps (`sync_contacts`, then `sync_history`, after the subscription and a
Solution Partner's credit line, the order of Meta's
`onboarding-business-app-users`), and returns Meta's answers in
`onboarded.coexistence_sync`: each `SyncOutcome::Requested` with the
`request_id` Meta support asks for, or `SyncOutcome::Refused` with Meta's
code (`2593107`, already requested; `2593108`, past 24 hours), which is
reported, not a failure. Tell the merchant the sync is running and to
keep the WhatsApp Business app open; the data arrives by webhook.
`InboxSink` records the echoes and the synced history in the merchant's
conversations
([CMS inbox guide](../cms-inbox/erasure.md#coexistence-the-merchant-also-uses-the-whatsapp-business-app)).

- **Turning it off**: `request.coexistence_sync(false)`, when you request
  the syncs yourself (`merchant.phone_number(pnid).sync_smb_app_data(…)`).
  `onboarded.needs_coexistence_sync()` still says the onboarding was a
  coexistence one.
- **The clock runs from the onboarding**: the syncs are the last steps,
  so a failure before them (`subscribe_app`, a Solution Partner's
  `share_credit_line`) holds them back until a `resume` gets past it.
  Resume promptly, and read `onboarded.coexistence_sync` (not
  `needs_coexistence_sync()`, which only says the onboarding was a
  coexistence one) to know they were made. A `resume` runs them only
  when the request's `finish_kind` is
  `FinishKind::WhatsappBusinessAppOnboarding`: `for_resume` leaves it
  `None`, so save it with the session and set it back.
- **Never twice**: each request is claimed in a record before it is
  posted (namespace `wa.es.coexistence` of the vault's store, keyed by
  number, tied to the stored token record, so a new signup syncs again;
  a record of a later signup than the attempt's is never taken over),
  and `resume` reads it. A request Meta answered is not posted again; one
  Meta refused before doing anything (a 4xx) is asked again by `resume`;
  **one whose answer was lost** (a timeout, a 5xx) is not: `resume` fails
  at its step with a `ValidationError` on `coexistence_sync`. Look for
  its webhooks (`smb_app_state_sync` for contacts, `history`), then
  resume with `coexistence_sync(false)`; if none arrive, request it
  yourself (safe: Meta refuses a repeat with `2593107`).
- **At most once, not exactly once**: the claim is written before the
  post, so a process that stops between the claim and Meta's answer,
  even before posting, leaves the number on the same manual way out as a
  lost answer; nothing clears a claim for you yet (a follow-up, roadmap
  L11d). Two signups of one number stored within the same second share a
  record (the vault keeps seconds): the second reports the first's
  answers.
- **Hosted signup** onboards to Cloud API only, so it syncs nothing.
