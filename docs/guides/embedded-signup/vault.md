# Embedded Signup: the vault, routing and offboarding

Part of [Embedded Signup: merchants connect their own number](../embedded-signup.md).

## 7. The token vault

- **Key:** 32 random bytes (`openssl rand -base64 32`) in your secret
  manager, never in the database that holds the vault. Key ids are 1–64
  characters of `A-Z a-z 0-9 - _ . :` and are stored with each record.
  `VaultKey::generate` cannot export its bytes: tests only. Lose the key and
  every merchant must connect again.
- **Rotation:** start with `VaultKeys::new(new_key).with_previous(old_key)`.
  Reads re-encrypt old records under the active key (`rotate_on_read`, on by
  default; turn it off on read-only replicas), tokens and the Solution
  Partner credit ledger alike. The vault cannot list its records, so walk
  *your* merchant table calling `vault.rotate(&waba_id)` for **every WABA
  you ever onboarded, offboarded ones included** (a Solution Partner's
  credit ledger outlives the token, and `rotate` re-seals it and the
  revocation marker of the business it names), plus
  `vault.rotate_business(&business_id)` for each business you revoked by
  business id alone (`revoke_business_credit_line`). Only then drop the old
  key: a record still under it fails with `CryptoError::InvalidKey`, and a
  Solution Partner's onboarding and `resume` of that merchant with it.
  Revocation goes on with what it can read: an unreadable token or credit
  record is skipped (the business then comes from the other one, or from
  the webhook's `owner_business_id`) and an unreadable revocation marker
  is replaced, but the allocation and any pending share recorded in an
  unreadable credit record are not seen (only what Meta's lookup lists is
  revoked), and with nothing readable naming the business the
  `InvalidKey` error is what comes back.
- Records are bound to their WABA id: a record copied into another WABA's
  entry fails to decrypt instead of handing out the wrong token.
- `TokenVault::store` trusts its input: every phone number id in the record
  is routed to that WABA. Only `onboard` (which checked the ids with Meta)
  should write it.
- **Expiry:** a business token from Embedded Signup defaults to never
  expiring (Meta's `facebook-login/facebook-login-for-business`); one
  generated to expire lasts 60 days, and nothing refreshes it
  (OPEN_QUESTIONS #8). `vault.token_expiry(&waba_id, DEFAULT_EXPIRY_LEAD)`
  answers on the vault's clock with a `TokenExpiry`: `Never` (no expiry
  recorded), `Fresh`, `ExpiresSoon { expires_at, remaining }` or
  `Expired`; `is_due()` is the last two. The lead is yours per call
  (`DEFAULT_EXPIRY_LEAD` is 7 days), and `expires_at == now + lead` is
  already due. It reads the record's clear `expires_at` and decrypts
  nothing: no key needed, no token in memory, no write. That copy is not
  authenticated; for the sealed one, `vault.get(&waba_id)` and then
  `stored.expiry(lead, now)`. The vault cannot list its records, so walk
  your merchant table (as for rotation) on a schedule, and notify once
  per `(waba_id, expires_at)`: a token stays due on every walk until the
  merchant connects again.

## 8. Route inbound webhooks to merchants

All merchants' webhooks arrive at your one callback URL. Messages and
statuses carry the business phone number id:

```rust
let Some(number) = event.phone_number_id() else { return Ok(()) }; // account/template events: use event.waba_id()
let Some(stored) = vault.get_by_phone_number(number).await? else { return Ok(()) }; // not connected (any more)
let merchant = merchant_of_waba(&stored.waba_id).await; // your table, the vault knows no tenants
```

To send one merchant's traffic elsewhere, pass
`CallbackOverride::new(url, verify_token)` to
`OnboardingRequest::subscribe_override`. Overrides only apply to some fields
(`messages`, calls, groups, coexistence sync); template and account webhooks
always go to the app's callback
([webhooks/override](https://developers.facebook.com/documentation/business-messaging/whatsapp/webhooks/override)).

## 9. Offboarding

- **The merchant disconnects in your CMS:** while their token still
  works, stop the webhooks with it
  (`client.with_token(stored.token).waba(stored.waba_id.clone()).unsubscribe_app().await?`),
  then `es.offboard(&waba_id, None, &vault).await?`, then your own
  mapping. `offboard` deletes the token and its phone index; a Solution
  Partner's `offboard` revokes the credit line **first** and deletes
  nothing if that fails.
- **Meta tells you:** `WebhookEvent::AccountUpdated`, with the merchant's
  WABA in `event.waba_id()` (for the `Partner*` events meta-whatsapp-rs takes it from
  `waba_info.waba_id`: Meta's entry id there is a business portfolio, kept
  as `entry_id`). On `AccountUpdateEvent::PartnerAppUninstalled` whose
  `waba_info.partner_app_id` is **your** app id (`es.app().app_id`; under a
  Multi-Partner Solution the other partners' uninstalls reach you too), the
  business removed your app: call `es.offboard(waba_id, owner, &vault)`,
  with `owner` the event's `waba_info.owner_business_id`; on
  `AccountDeleted`, `vault.delete`. `AccountOffboarded`, and
  `PartnerRemoved` with disconnection details, concern coexistence numbers
  that changed device or number: ask the merchant to reconnect.
  `PartnerRemoved` without them means the merchant unshared the WABA.
  Either way a Solution Partner revokes its credit line **at once**
  ([below](solution-partner.md#solution-partner-mode); by business with
  `revoke_business_credit_line` when the event names no WABA), unless the
  event's `waba_info.solution_partner_business_ids` (sent under a
  Multi-Partner Solution only) does not list its own business: that
  removal is from a solution it is not in. A merchant who reconnects
  onboards again, and funding them again takes
  `.reshare_after_revocation()`. Pass `owner_business_id` only from a
  delivery whose signature was checked.
- **The token stops working:** `ErrorKind::Authentication` (190) on a
  merchant's calls. Nothing refreshes tokens; the merchant runs Embedded
  Signup again. When Meta reported an expiry, the vault tells you ahead of
  time ([§ 7](#7-the-token-vault): `TokenVault::token_expiry`).
