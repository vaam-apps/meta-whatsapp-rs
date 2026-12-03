# Service: Number settings

Part of [Run the service: meta-whatsapp-server](../server.md).

## Number settings

Scope `numbers` (roadmap M5c3), on a number of your tenant (another's is
`404`, nothing asked of Meta). `GET /v1/numbers/{pn}` now reports the
number's `messaging_limit_tier` (`TIER_250`, `TIER_1K`, `TIER_10K`,
`TIER_100K`, `TIER_UNLIMITED`, …) beside its quality rating and throughput.

| Route | Does |
| --- | --- |
| `GET /v1/numbers/{pn}/settings` | local storage, and payload encryption's `status` and key fingerprint |
| `PATCH /v1/numbers/{pn}/settings` | **one** setting per call: `identity_key_check`, `local_storage` (`{enabled, data_localization_region}`; only while the number is not registered, Meta's rule), `search_visibility` (`VISIBLE`, `HIDDEN`), `security_notifications`, `notify_user_change_number`; answers `{setting}` |
| `PUT`, `DELETE /v1/numbers/{pn}/settings/payload-encryption` | payload encryption on (`{client_encryption_key}`, your **public** key in base64) or off; `204` |
| `GET`, `PUT`, `DELETE /v1/numbers/{pn}/username`, `GET …/username/suggestions` | the business username (3 to 35 characters, Meta's format; `force_transfer` moves it from another number of the portfolio); the usernames WhatsApp reserved |
| `GET`, `POST /v1/numbers/{pn}/official-business-account` | the status; the application (audited, takes an `Idempotency-Key`) |
| `GET`, `PUT /v1/numbers/{pn}/compliance-info` | India's business compliance information; the declaration (the legal act, below) |
| `GET /v1/numbers/{pn}/health-status` | whether messages can be sent through the number, and each node's status |
| `GET /v1/wabas/{waba_id}/health-status` | the same for your WABA: `can_send_message` and the nodes you own or already hold (your WABA, your numbers, its templates, the business portfolio, the app); another tenant's WABA is `404`, nothing asked of Meta |
| `GET`, `PUT`, `DELETE /v1/numbers/{pn}/webhook-override` | the number's own webhook URL (`{url}`, `null` for none; `numbers`); divert its webhooks to your URL (scope `webhook_override`, and off unless the deployment enables it); restore delivery to the service (`numbers`, always allowed) |
| `GET`, `PUT /v1/numbers/{pn}/conversational-components` | the welcome message flag, ice breakers (4 of 80 characters) and commands (30; names of 32 and hints of 256) |
| `DELETE /v1/numbers/{pn}/contact-book/{bsuid}` | erase one user's contact book entry at Meta (irreversible; scope `erasure`, audited) |

- **Payload encryption keys are secrets.** The key is in the request body
  only: not in a log, an error, a `Debug` or an answer (a private key or a
  value that is not base64 is `422 invalid_request` on
  `client_encryption_key`, never quoted). Meta's own `cloud_encryption_key`
  is not answered: the settings read gives the status and your key's
  fingerprint. Meta's error texts on these calls are withheld, and a
  call cut by a timeout is not replayed (`504`: read the settings before
  asking again).
- **Every legal act is sent exactly once.** The service sends the
  compliance declaration, the partner and billing acts and the max price
  agreement through a client that never retries, so a timeout or a `5xx`
  is `504`/`502` with `may_have_been_sent` and nothing is replayed (read
  the state before asking again).
- **One legal act is off until you turn it on.** The India compliance
  information declaration (`PUT …/compliance-info`) answers `403
  feature_not_available`, with nothing asked of Meta, unless the
  deployment sets `WA_SERVER_LEGAL_ACTS=on`; turned on, it is taken only
  when a tenant's key asks, and is **audited** (`compliance_info_set`,
  with the tenant, WABA, number, the key's public id and the outcome;
  never what it says). The Official Business Account application is not
  gated (it is an application for Meta's review): it is audited
  (`official_business_account_requested`), takes an `Idempotency-Key` and
  is never replayed after a timeout. The contact book erasure is not gated
  either: it is a data-subject erasure your tenant performs explicitly,
  with the separate scope `erasure`, audited (`contact_book_entry_deleted`,
  never whose entry), irreversible, and takes only a BSUID (a phone number
  is `422`).
- **Bounds.** Meta's documented limits are checked before any request
  (`422` on the field); where Meta states none the service's own apply:
  links are `http` or `https` without credentials, texts have no control,
  bidi override or zero-width character, short texts are at most 128
  characters and free texts 1024.
- **The webhook override hides the number from the service.** With an
  override Meta delivers the number's `messages`, `calls`, `history` and the
  other supported webhooks (never templates' or accounts') to your URL
  instead of the service, whose inbox, events and OTP delivery statuses for
  that number then go quiet. So `PUT …/webhook-override` (`{url,
  verify_token}`, `204`) takes **a scope of its own, `webhook_override`**,
  which `numbers` does not grant and no key holds until an operator gives it
  (a key without it is `403 forbidden`, nothing asked of Meta, the vault
  unread; reading and clearing stay `numbers`'), and is `403
  feature_not_available`, with nothing asked of Meta, unless the deployment
  sets `WA_SERVER_NUMBER_WEBHOOK_OVERRIDE=on` (roadmap M5c6, design D441;
  both pending the owner's confirmation before the first release). Turned on, the URL goes through **the same
  check as a webhook endpoint's** (`https`, no credentials in it, a host the
  operator listed in `WA_SERVER_WEBHOOK_ALLOWED_DESTINATIONS`, every address
  it resolves to allowed, never a private, loopback, link-local or metadata
  one unless the operator listed its range): refused, it is `422` on `url`
  and nothing is sent, whatever the reason; Meta is given the URL in the one
  serialization the check read (a backslash or a tab in it does not reach
  a parser that reads it differently); the check holds at the set, since
  Meta, not the service, connects to the URL later (a host the URL names
  can change its address afterwards: list only hosts you trust, and not the
  service's own); with no webhooks out configured,
  `409 webhooks_not_configured`. Meta's limits apply: the URL at most 200
  characters, the verify token (the one Meta echoes to verify the URL) not
  empty. The set is audited (`webhook_override_set`, tenant, WABA, number,
  the key's public id, the outcome), and a refused one too, as a warning
  (`webhook_override_refused`, with the reason); the URL, the verify token
  and Meta's error texts are in no log, audit event, error or answer.
  **Clearing is always allowed** to the number's owner (and to an operator's
  platform key acting for the tenant), whatever the setting:
  `DELETE …/webhook-override` restores delivery to the service
  (`webhook_override_cleared`). `GET` answers the number's own URL only,
  never the WABA's override or the service's own callback.
- **Not offered**: changing the number's `webhook_url` or
  `connection_status` (the service owns the number's events), the WABA-level
  callback override, calling settings (roadmap M5e), bot details and the
  coexistence data sync. No call of these routes was run against Meta live.
