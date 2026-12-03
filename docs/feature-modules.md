# The feature modules

Part of [meta-whatsapp-rs architecture](architecture.md).

## Feature modules

### Messages (`meta_whatsapp_client::messages`)

`OutboundMessage { recipient: Recipient (flattened), context?, biz_opaque_callback_data?, category? (Direct Send), ttl_seconds? (Direct Send), direct_send_config? (Direct Send), content: MessageContent }`
where `MessageContent` is an internally tagged enum on `type`: text, image,
audio, video, document, sticker, location, contacts, interactive (button,
list, cta_url, location_request_message, flow, product, product_list,
catalog_message, carousel, voice_call, call_permission_request,
request_contact_info, address_message), reaction, pin/unpin, template, and a
`Raw` escape hatch that refuses envelope keys. Constructors cover the common
cases (`OutboundMessage::text(to, body)`, …). Every documented limit is
checked locally before sending; templates run `TemplateMessage::validate`.
`mark_read(message_id)` (idempotent) and
`mark_read_with_typing_indicator(message_id)` (not replayed: a late retry
could show "typing…" after the reply). `SendResponse { messaging_product,
contacts: [{input, wa_id?, user_id?, parent_user_id?}], messages: [{id,
group_id?, message_status?}] }` — shared with the MM API.

Recipient addressing follows the BSUID rules in `meta_whatsapp_core::recipient`.

### Media (`meta_whatsapp_client::media`)

Upload (multipart: `file`, `type`, `messaging_product`; MIME type and size
checked first), `url(media_id)` → `{url, mime_type, sha256, file_size, id}`,
`download(media_id)` → streaming body with a `verified()` adaptor that
hashes while streaming (a mismatch is `TransportError::Integrity`,
retryable), `download_bytes` with a size cap (pre-allocation never trusts
Meta's reported size beyond 16 MiB), `delete`. A download that answers
non-2xx is read to at most 64 KiB (`request::STREAMED_ERROR_BODY_CAP`),
then the stream is dropped and what was read decoded as any error body
(`GraphRequest::send_streaming`); the 2xx body is the caller's to bound.
Resumable Upload API
(`/{app_id}/uploads` → `upload:<id>` sessions, `file_offset`, `Authorization:
OAuth` on every step so the token never sits in a URL) returning a
`meta_whatsapp_core::ids::UploadHandle` for template `header_handle`s.

### Templates (`meta_whatsapp_client::templates`)

CRUD + library + migrate + compare. Two builder families that must not be
confused:

- **Definition** (creating/editing a template): `TemplateDefinition { name,
  language, category, parameter_format, components: [Header|Body|Footer|Buttons|Carousel|LimitedTimeOffer…] }` with examples.
- **Invocation** (sending): `TemplateMessage { name, language, components:
  [header params, body params, button params by index/sub_type] }`, embedded
  in `MessageContent::Template`.

Named and positional parameters are both supported (`parameter_format`).

### Authentication (`meta_whatsapp_client::authentication`)

Authentication template definitions (copy code, one-tap with
`supported_apps` package/signature hash, zero-tap with
`zero_tap_terms_accepted`), `add_security_recommendation`,
`code_expiration_minutes`, previews, bulk upsert.

`OtpService` on `KvStore` + `Clock`:

- Recipients are **strict E.164 with `+`**. Meta prepends the sending
  number's country code to a number without `+`, so a digits-only key would
  let `12015553931` (delivered to `+91 12015553931`) verify `+12015553931` —
  an account takeover. The code is sent to exactly `+<digits>` and keyed by
  those digits. BSUID-only recipients are refused locally (OTP buttons need
  a phone number; Meta's `131062`).
- Challenges are **scoped to the service**: the store key is
  HMAC(pepper, `"wa.otp.key" | scope | digits | purpose`), where the scope is
  the sending `phone_number_id` and the required `OtpConfig::namespace`
  (the tenant; `OtpConfig::new(namespace)`, no `Default`),
  netstring-encoded so neither can be shifted into the other. Services
  sharing a store and a pepper (several merchants of one integrator) never
  see each other's codes, cooldowns or issue limits, on their own numbers
  or on a shared one. A blank namespace (or one with edge whitespace,
  control characters or format characters, `Cf`) is a config error;
  changing the
  scope (or upgrading across the commit that introduced it) invalidates
  outstanding codes. Making the namespace required kept the encoding: a
  service that had set one derives the same keys.
- `issue(recipient, purpose) → IssueOutcome { Sent(Challenge{id, expires_at,
  message_id}), CoolingDown{retry_after}, RateLimited{retry_after} }`:
  CSPRNG numeric code (length 4–8), only an HMAC-SHA256 of it stored under a
  server pepper (`SecretBytes`): HMAC(pepper, `"wa.otp.code" | key |
  challenge id | code`), so a record copied to another key (by anyone who
  can write the store but lacks the pepper) never verifies there. Keys are
  HMACs too (no raw phone number in the store); the namespace and the
  purpose are server-side constants, never request input. The code goes out through `Messages::send`
  (`OutboundMessage::template`), so the send checks and the private
  response decoding apply. Resend cooldown (30 s) and a per-recipient
  issue limit (default 5 per sliding hour per number and purpose, per
  service scope; opting out is explicit) bound brute force to ~0.06 %/day
  for 6 digits. A challenge is removed only
  when the send was provably rejected (4xx, throttling); after a timeout or
  5xx it stays, because the code may have been delivered. The line is
  `Error::may_have_been_sent`, the one integrators use for their own
  sends.
- `verify(recipient, purpose, code) → VerifyOutcome { Verified, Invalid {
  attempts_left }, Expired, TooManyAttempts, NotFound }`: constant-time
  compare; attempts counted with `compare_and_swap` before comparing, so
  concurrent guesses cannot exceed the limit; a verified challenge is
  consumed (single use).
- The code never appears in logs, errors, or `Debug` output.

### In-App Signup (`meta_whatsapp_client::signups`), WABA (`waba`), phone numbers (`phone_numbers`), business profile, QR codes, block users, commerce, analytics, marketing (MM API), flows, groups, calling, thread control (`thread_control`)

Typed endpoint wrappers per the rules above. Flows additionally provides
the data-endpoint crypto (feature `flows-endpoint`): decrypt
`{encrypted_flow_data, encrypted_aes_key, initial_vector}` with the business
RSA private key (RSA-OAEP-SHA256 → AES-128-GCM), and encrypt the response
with the same key and the bit-flipped IV. RSA goes through `aws-lc-rs`
(constant-time), never the `rsa` crate (RUSTSEC-2023-0071, Marvin timing
attack, unfixed) — the endpoint decrypts attacker-supplied ciphertext.
