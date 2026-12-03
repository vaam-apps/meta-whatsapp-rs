# Production: secrets and the vault key

Part of [Production](../production.md).

## 2. Secrets and keys

| Secret | Used for | Keep it | Rotate |
| --- | --- | --- | --- |
| system user token | your own number (OTP, order messages) | secret manager | generate a new one in Business Settings, deploy, revoke the old |
| app secret | webhook signatures, the code exchange, the app token for `debug_token` | secret manager | list old and new in `SignatureVerifier::new` while rolling out, then drop the old |
| verify token | webhook `GET` verification | secret manager | change it in the dashboard and in your config together |
| vault key(s) | encrypting merchants' tokens, and a Solution Partner's credit ledger | secret manager, **not** the vault's database | at least yearly, at once on a suspected exposure ([below](#vault-key-cadence)): `VaultKeys::new(new).with_previous(old)`, `vault.rotate(&waba_id)` for every WABA ever onboarded (offboarded ones too: the credit ledger outlives the token), `vault.rotate_business(&business_id)` for each business revoked by business id alone, then drop the old key once none failed |
| OTP pepper | keyed hashes of codes and numbers | secret manager, not the OTP database | invalidates outstanding codes and resets limits |
| merchants' business tokens | acting as a merchant | the vault only | merchant reconnects (no refresh) |
| two-step PINs | registering numbers | not stored by meta-whatsapp-rs; the examples ask the merchant per attempt | asked per attempt, never stored ([decided](../../open-questions/embedded-signup-onboarding-merchants.md#embedded-signup-onboarding-merchants) 4) |

### Vault key cadence

The vault key is yours to keep and to rotate (`OPEN_QUESTIONS.md` #9,
decided: custody stays the integrator's, rotation on demand, the schedule
the operator's). The cadence to keep:

- **At least once a year**, on a date you put in your operations
  calendar.
- **At once on a suspected exposure**: a leaked environment, a secret
  manager whose access you cannot account for, a departing operator who
  held it, a backup of the key found where it should not be. Rotate
  first, investigate second: a database dump together with the key opens
  every merchant's token, so a stolen key is worth rotating even before
  you know whether the database went too.
- **Drop the old key only when a rotation reports no failure.** A record
  sealed under a key you dropped never opens again: the merchant
  reconnects, and a Solution Partner's credit ledger or revocation marker
  is lost with it (an offboarded merchant's line can then no longer be
  revoked from it). With the library: rotate every WABA ever onboarded
  (`vault.rotate(&waba_id)`, offboarded ones too) and every business
  revoked by business id alone (`vault.rotate_business(&business_id)`),
  and keep the previous key until none of those calls fails. With the
  service (`meta-whatsapp-server`): `POST /v1/admin/vault/rotate` or
  `meta-whatsapp-server vault rotate` walks every bound WABA and, since
  roadmap M3a, every record kept past a binding (the credit ledgers and
  revocation markers of Solution Partner mode, which no binding names once
  their WABA left); drop the old key only once both `failed` and
  `failed_records` are empty (the command exits non-zero until they are).

A rotation is safe to repeat: a record already under the active key is
read, not rewritten. Keep the previous key in `WA_VAULT_PREVIOUS_KEYS`
(or `VaultKeys::with_previous`) from the deploy that introduces the new
one until the clean rotation.

The webhook signing secrets have a key of their own, `WA_SERVER_DATA_KEY`:
after it changes, `meta-whatsapp-server webhooks reseal` (or `POST
/v1/admin/webhooks/reseal`) seals them again under the new key, and the old
one leaves `WA_SERVER_DATA_PREVIOUS_KEYS` once a run reports nothing
skipped and nothing unreadable (steps in the
[server guide](../server/webhooks-out.md#rotating-the-data-key)).

`AccessToken`, `AppSecret`, `VerifyToken`, `SecretBytes`, `SignupCode`,
`TwoStepPin`, `OtpPepper` and `VaultKey` print `[REDACTED]` (or only an id)
in `Debug`; the value comes out only through `expose_secret()`. Call it at
the boundary that needs it and nowhere near a log line. A link Meta
answers with that opens something for whoever holds it (a Flow's preview
link, a Flow asset's signed download link) is a `SecretUrl`: its `Debug`
keeps the host and path and prints `<redacted>` for every query value,
user info and fragment; `expose_secret()` gives the whole link, and so
does serializing it, so do not log a serialized response that holds one.
A media download URL (`MediaInfo::url`) stays a `String`, since it opens
nothing without the token and expires after five minutes, but
`MediaInfo`'s `Debug` (and so `MediaDownload`'s, `VerifiedDownload`'s and
`DownloadedMedia`'s) shows it the same way: its signature is
credential-shaped and logs outlive it. `DownloadedMedia`'s `Debug` shows
the file's length (`data_len`), not its bytes. Inbound webhooks carry the
same links: `MediaContent::url` (a media message's, an echo's, a call
recording's) and the Meta CDN links of a Click to WhatsApp `Referral`
(`image_url`, `video_url`, `thumbnail_url`) stay `String`s too and print
that way, so a logged `WebhookEvent` or payload holds no signature in
those fields; serializing one still writes them whole. What the crate
did not parse is kept, and printed, as Meta sent it: the `raw` JSON of an
`Unknown` field or message type and the body of an `Unparsed` event can
hold such a link, so do not log those whole. Both crates use
`meta_whatsapp_core::secret::RedactedUrl` for it, which you can use for
your own types. A group invite link (`GroupUpdate::invite_link` in a
webhook, `InviteLink::invite_link` from `Group::invite_link` and
`reset_invite_link`) carries its code in the path, so its `Debug` keeps
only scheme and host (`https://chat.whatsapp.com/<redacted>`), through
`meta_whatsapp_core::secret::RedactedPath`, and an invite link answer
that does not decode gives an `Error::Decode` without the body.

The client attaches a token to the configured Graph endpoint (scheme, host
and port), to `https://lookaside.fbsbx.com`, Meta's media download host,
and to one URL on `api.facebook.com`, the Parent BSUID Accounts API:
`GET https://api.facebook.com/{business id}/parent-bsuid-accounts` (no
other path, method, scheme or port on that host). A
request to any other URL with a token fails locally (`Error::Validation`
on `url`), and so does a credential header set by hand
(`GraphRequest::header` refuses `Authorization`, `Proxy-Authorization`
and `Cookie`). The check covers the URL the client asked for; the stock
transport follows no redirect that would carry the token (a hop that keeps
scheme, host and port: the `3xx` is an `Error::Http`), and follows one to
another origin without it. Behind a Graph proxy (`ClientBuilder::endpoint`), the token goes
to the proxy, the media host and that one URL, not to `graph.facebook.com`;
if every request must leave through your proxy, configure it on the
transport instead. `HTTPS_PROXY` keeps the stock transport's redirect
rule. For a proxy set in code, build two proxied `reqwest::Client`s, both
with `.referer(false)`, the second also with
`.redirect(meta_whatsapp_adapters::http::credential_redirect_policy())`,
and pass them to `ReqwestTransport::with_clients(plain, credentialed)`:
the second sends every request that carries a credential. A single
client given to `ReqwestTransport::with_client` (deprecated) sends every request, the
token's included, with its own redirect policy, which the transport cannot
change: build it with `credential_redirect_policy()` or
`reqwest::redirect::Policy::none()`, never reqwest's default, which
forwards the token on a redirect within an origin. A URL with a user name
or password is refused before sending (`Error::Validation` on `url`): it
would go out as a credential no rule checks.
