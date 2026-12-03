# Service: Calling

Part of [Run the service: meta-whatsapp-server](../server.md).

## Calling

A number's calling (roadmap M5e; Meta's `calling` pages and
`reference/whatsapp-business-phone-number/calling-api`). Scope `calls` (the
name is **pending the owner's confirmation before the first release**, and
`send` does not grant it), on a number of the key's tenant, with the WABA's
token. The service does **signalling only**: the SDP offers and answers are
yours, produced and consumed by your own WebRTC stack, and are passed to
Meta unparsed. A user's call reaches you as a `call_updated` event (the
`connect` event carries the user's SDP offer) in `/v1/events` and your
webhook endpoints, as before.

| Route | Does |
| --- | --- |
| `GET`, `PATCH /v1/numbers/{pn}/call-settings` | the `calling` object: `status`, `call_icon_visibility`, `call_icons`, `call_hours`, `callback_permission_status`, `sip`, `audio`, `voicemail`; the read adds Meta's `restrictions`. A change sets the fields it names (at least one), **`call_hours` as a whole** (a `holiday_schedule` left out clears it), `204`; users' apps may take up to 7 days to show it |
| `GET /v1/numbers/{pn}/call-permissions?phone=&user_id=` | whether the number may call a user and what it may do next: `{status, expiration_time, actions: [{action_name, can_perform_action, limits}]}`. The user is a phone number (E.164 with its `+`, encoded `%2B`), a BSUID or a parent BSUID; with both Meta uses the phone. **Name the user by `user_id` (the BSUID) first**: a phone number may be absent from a webhook (BSUIDs are mandatory), and no record of the service is keyed by either |
| `POST /v1/numbers/{pn}/calls` | place a call: `{to: {phone?, user_id?}, sdp_offer, biz_opaque_callback_data?, recording?, transcription?}` → **`201 {call_id}`**; takes an `Idempotency-Key`; needs the user's permission first (Meta's `138006` otherwise) |
| `POST /v1/numbers/{pn}/calls/{call_id}/pre-accept`, `…/accept` | answer a user's call with `{sdp_answer}` (`accept` also takes `biz_opaque_callback_data`, `recording`, `transcription`); `204`. Accept within 30 to 60 seconds of the `connect` event, and start sending media only after it |
| `POST /v1/numbers/{pn}/calls/{call_id}/reject`, `…/terminate` | reject a user's call; end a call in either direction (`204`; do it also after the media ended, for an accurate price) |
| `GET /v1/wabas/{waba_id}/analytics/calls` | call analytics, scope `analytics`: `start`, `end`, `granularity` (`HALF_HOUR`, `DAILY`, `MONTHLY`), `phone_numbers`, `country_codes`, `directions` (`USER_INITIATED`, `BUSINESS_INITIATED`), `dimensions` (`phone`, `direction`, `country`), `metric_types` (`COUNT`, `COST`, `AVERAGE_DURATION`) |

**The Messaging Account of a call** (roadmap L29, design D310-D312).
Meta's `calling` pages take `messaging_account_id` on every action of a
call (`connect`, `pre_accept`, `accept`, `reject`, `terminate`), the same
value on each, and refuse an action from another Messaging Account for a
call one already handles. Under `WA_SERVER_SEND_MESSAGING_ACCOUNT_ID` (on;
the setting of the sends, see [Send messages](send-messages.md#send-messages)) the service
names the number's binding's WABA id on every action, so a token that
reaches several Messaging Accounts on the number still acts as one. Your
body cannot choose it: `messaging_account_id` (or the deprecated
`paid_messaging_account_id`) in a connect, pre-accept or accept body is
`422 invalid_request` on `body`, nothing sent; reject and terminate take no
body. The value is the binding's as it stands for each request, and
nothing of it is kept with the call: if a same-tenant attach moves the
number to another WABA in the middle of a call, the next action names the
new one (the token it is sent with is the new binding's), and Meta may
refuse it as another account's call. The settings and permission routes
carry no such field. With the setting `off` no action names one.

**A call is the number's, or it does not exist** (design D210). Meta
documents no way to read a call by its id, so the service keeps a record
of the calls each number holds, and a call action looks the call up there
**before the tenant's token is opened**: another tenant's call, another
number's, one the service has not seen and an id no call has are all `404
not_found`, with nothing asked of Meta. Two things write the record: a
`calls` event for the number (a user's call ringing, a status, a hang-up),
and the call you place yourself. It lives 24 hours since the call's last
event (so a call action a day after the call is `404`). A call signalled
over SIP is not these routes' to answer, and Meta delivers its webhooks only
with `sip.webhook_delivery` enabled: without an event the service holds no
record of it.

**Recording and transcription are your choice for each call.** The
service sends `recording` and `transcription` (`{status: ENABLED, purpose,
announcement_language}`; `DISABLED` opts out) only when the request carries
them, and never by default. When enabled, Meta plays an announcement of the
purpose to both participants first, and a participant who does not consent
ends the call: the consent is Meta's announcement and your policy, and the
service decides nothing about it. The result arrives as a
`call_recording_available` or `call_transcription_available` event with a
media id (downloaded within 7 days through the media route,
`GET /v1/numbers/{pn}/media/{id}`, which asks Meta for the id on the
number; Meta's pages do not say it serves a recording or a transcript that
way, and it has not been run against Meta: if it answers `404` for them,
that is the open question of design D414). The call permission request is
the send route's `interactive` message of type `call_permission_request`
(window rules and `Idempotency-Key` as any send).

**Secrets.** An SDP offer or answer holds addresses and ICE credentials; it
is in the request that carries it and in no log, error or audit event. A
SIP server's password is **not in `GET …/call-settings`** (it is never
asked for there). The one route that answers it is `GET
/v1/numbers/{pn}/call-settings/sip-credentials`, for a key with the scope
`call_credentials` and only when the deployment sets
`WA_SERVER_CALL_SIP_CREDENTIALS=on`; the answer is `no-store`, audited as
`call_sip_credentials_read` (who and which number), and the password is in
no log, error, audit event or idempotency record (design D410, D413,
proposals). A
failed call answers Meta's code and the service's kind (`409` and
`call_permission_missing` for `138006`, `429` and `call_limit_reached`,
`502` and `call_connection_failed`, ... with `error.graph.code`; roadmap
L28), never Meta's text. The changes' `audit` events (`call_settings_updated`,
`call_connect_requested`, `call_pre_accepted`, `call_accepted`,
`call_rejected`, `call_terminated`) hold the tenant, the WABA, the number's
id, the key's id, the outcome (`unknown` when the call may have gone
through unanswered), the settings' **section names** and whether recording
or transcription was enabled; never who was called, which call, an SDP or
a SIP host.

A voicemail announcement is uploaded with `POST
/v1/numbers/{pn}/call-settings/voicemail-announcement` (a multipart `file`
of Ogg with Opus, at most 16 MiB, `201 {media_id}`, an `Idempotency-Key`;
Meta wants it under 60 seconds and refuses longer): name the id in the
settings' `voicemail.audio.default.announcement_media_id`, which the service
looks up as the number's own before it changes the settings.

Not offered: call buttons and deep links, a typed transcript document.
Actions are never repeated after a timeout: read the call's events.
