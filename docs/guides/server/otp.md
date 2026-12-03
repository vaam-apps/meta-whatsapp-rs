# Service: OTP

Part of [Run the service: meta-whatsapp-server](../server.md).

## OTP

One-time passcodes over WhatsApp, for a login or a password reset
(scope `otp`; roadmap M3c). The service runs the library's OTP service:
codes are random, kept only as keyed hashes (under `WA_OTP_PEPPER`),
compared in constant time, expire, and allow a few attempts; a recipient
gets a new code at most every 30 seconds and 5 an hour for one purpose.
You never see the code: Meta delivers it, your user types it, you check
it.

| Route | Does |
| --- | --- |
| `POST /v1/otp/issue` | `{phone, purpose?}`: send a code to `phone` (E.164 with its `+`) with your authentication template; `200` with `{"status": "sent", "challenge_id", "expires_at"}`, or `{"status": "cooling_down" \| "rate_limited", "retry_after_seconds"}` and nothing sent; takes an `Idempotency-Key` |
| `POST /v1/otp/verify` | `{phone, purpose?, code}`: check the code your user typed; `200` with `{"result": "verified"}`, `{"result": "invalid", "attempts_left"}`, `expired`, `too_many_attempts` or `not_found`. Every check of an outstanding code counts as an attempt |

```bash
curl -sS -X POST "$WA_SERVER/v1/otp/issue" -H "Authorization: Bearer $KEY" \
  -H "Idempotency-Key: login:user-881:1" -H "Content-Type: application/json" \
  -d '{"phone": "+16505551234", "purpose": "login"}'
curl -sS -X POST "$WA_SERVER/v1/otp/verify" -H "Authorization: Bearer $KEY" \
  -H "Content-Type: application/json" \
  -d '{"phone": "+16505551234", "purpose": "login", "code": "123456"}'
```

- **Outcomes are `200`**, never errors: branch on `status` and `result`.
  Errors are for what you must fix: `422` on `phone` (no `+`, separators,
  a BSUID: Meta cannot send an authentication template to a BSUID), on
  `purpose` (1 to 64 of `[A-Za-z0-9._:-]`, `login` when absent) or on
  `code` (1 to 15 characters); `409 otp_not_configured` (below); `429
  too_many_requests` past your tenant's budget (5 issues and 20 checks a
  second by default); Meta's errors on a send, with
  `may_have_been_sent`: when it is `true` (a timeout, a Meta failure)
  the code may be on its way and still verifies, so do not issue
  another at once, let the user type what arrives.
- **Codes are your tenant's.** A code verifies only for the tenant that
  issued it, the phone number and the purpose it was sent for: another
  tenant checking it, on the same sending number too, gets `not_found`
  and costs it no attempt. The purpose is a constant of your code
  (`login`, `reset_password`), never a value your end user chooses.
- **Which number sends it** (decision D8): the operator sets each
  tenant's OTP settings, the sending number (one of the tenant's own),
  the approved authentication template and its language, and the
  limits. A tenant without settings sends from the default OTP tenant's
  number (`WA_SERVER_OTP_DEFAULT_TENANT`, the platform's), with that
  tenant's template; the user then sees the platform's name. No
  settings and no default, a default tenant that is suspended, deleted
  or without settings, or settings naming a number the tenant no longer
  holds: `409 otp_not_configured`, nothing sent (`doctor` warns about
  the default tenant, below). Changing a tenant's sending number kills
  its codes in flight.
- **The platform's number has one limit per recipient.** On the default
  OTP tenant's number, every tenant and purpose sending from it share
  that tenant's issue limit per recipient (5 codes an hour by default),
  on top of each tenant's own: past it, `rate_limited`. So tenants
  sharing the platform's number cannot send one person five codes an
  hour each, on the platform's bill; the cost is that one tenant's codes
  to a recipient count against the others'. A tenant with its own
  number and settings has only its own limits. An answer that sent
  nothing (`cooling_down`, your own `rate_limited`, a refusal before the
  send) does not count; a timeout does.
- **The code is in no answer, log or error.** A failed send keeps Meta's
  code and trace id, never its text or `details` (a template error could
  quote its parameter, the code). The idempotency record of an issue
  keeps the answer (no code) and a fingerprint keyed with the pepper, so
  a database dump does not name the recipient. Throttling by IP stays
  yours: the service sees only your backend.

The operator's routes (admin key):

```bash
curl -sS -X PUT "$WA_SERVER/v1/admin/tenants/merchant-42/otp" \
  -H "Authorization: Bearer $ADMIN_KEY" -H "Content-Type: application/json" \
  -d '{"phone_number_id": "106540352242922",
       "template": {"name": "login_code", "language": "en_US"},
       "ttl_seconds": 600, "issue_limit": {"max_issues": 5, "window_seconds": 3600}}'
```

`PUT /v1/admin/tenants/{id}/otp` replaces the settings whole and answers
them with every limit filled in (6 digits, 600 seconds, 5 attempts, a
30-second cooldown, 5 codes an hour per recipient and purpose by
default; the issue limit cannot be turned off); `422` on
`phone_number_id` when the number is not the tenant's. `GET` reads them
(`404` when the tenant has none of its own), `DELETE` clears them. Keep
`ttl_seconds` equal to the template's `code_expiration_minutes`, so the
message never promises a lifetime the code does not have. Each change is
an `audit` event.
