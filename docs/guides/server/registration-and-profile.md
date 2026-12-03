# Service: Registration and profile

Part of [Run the service: meta-whatsapp-server](../server.md).

## Registration and the two-step PIN

A number added in WhatsApp Manager, or by Embedded Signup, is registered
for the Cloud API before it sends (scope `numbers`; roadmap M3d). The
PIN is the merchant's: have them type it for each attempt and pass it
through; the service stores it nowhere (design D6).

| Route | Body | Does |
| --- | --- | --- |
| `POST /v1/numbers/{pn}/request-code` | `{"code_method": "SMS", "language": "en_US"}` (or `VOICE`) | Meta sends the number a code |
| `POST /v1/numbers/{pn}/verify-code` | `{"code": "123-830"}` (hyphens dropped) | submits it |
| `POST /v1/numbers/{pn}/register` | `{"pin": "212834"}`, optionally `"data_localization_region": "CH"` | registers the number with its PIN: the current one, or the one it gets when it has none |
| `POST /v1/numbers/{pn}/two-step-pin` | `{"pin": "212834"}` | sets a new PIN (there is no call to turn it off) |
| `POST /v1/numbers/{pn}/deregister` | `{"confirm": "106540352242922"}`, the path's number again | the number stops sending and receiving through the Cloud API until registered again |

Each answers `200` with `phone_number_id` and a `status`
(`code_requested`, `code_verified`, `registered`, `pin_set`,
`deregistered`).

```bash
curl -sS -X POST "$WA_SERVER/v1/numbers/106540352242922/register" \
  -H "Authorization: Bearer $KEY" -H "Idempotency-Key: number-106540352242922:register-1" \
  -H "Content-Type: application/json" -d '{"pin": "212834"}'
```

- **The PIN and the code go to Meta and nowhere else**: not into an
  answer, a log line at any level, an error, an audit event, an
  idempotency record, an event or a metric. A body that does not parse
  is `422` on `body`, without quoting it; a PIN that is not six digits is
  `422` on `pin`, and Meta is never asked.
- **Meta's error texts are dropped** on these routes, `details`
  included (they could quote the request): the answer keeps Meta's
  code and trace id. A wrong PIN is `409 two_step_verification`, Meta's
  72-hour lock or an unverified number `409 registration`.
- **Attempts are counted per number** for every replica together, after
  the number is found to be yours: 5 registrations and deregistrations
  in 72 hours (Meta allows 10 of each and then locks the number for 72 hours;
  two of the service's windows back to back stay within it), 10 codes
  requested and checked an hour. Past it, `429 too_many_requests` with
  `Retry-After` the rest of the window, and nothing is asked of Meta. A
  malformed body spends no attempt.
- **`Idempotency-Key`** on `request-code`, `register` and `deregister`.
  A registration's key covers the number and the region, never the PIN:
  a repeat under a kept key with another PIN gets the first answer back.
  A wrong PIN frees the key (nothing was registered), so retry the
  corrected PIN under it.
- **Deregistering is destructive**: the body names the number again, and
  each deregistration, like each PIN change, is an audit event with the
  key's public id. Meta keeps the number's history and its local storage
  setting, and refuses to deregister a number also on the WhatsApp
  Business app (with a code its pages do not list: `502 unknown`,
  `may_have_been_sent: false`, the key freed). The number stays bound to your tenant; its sends fail
  with `409 registration` until it is registered again.

## Profile picture and display name

Scope `numbers` (roadmap M5c2); the picture's upload is scope `media`.

`GET /v1/numbers/{pn}/profile` answers the business profile: `about`,
`address`, `description`, `email`, `profile_picture_url`, `websites` and
`vertical`. `PATCH` changes the fields it carries (the others stay) and
answers the whole profile after the change; an address is at most 256
characters and a vertical cannot be `UNDEFINED` or `NOT_A_BIZ`; a
website is an `http` or `https` URL without credentials, an email has
the shape `name@host`, and no text carries a control, bidi override or
zero-width character (`422` on the field, before Meta is asked).

**The picture** is set from a resumable upload of the same number
([Resumable uploads](media.md#resumable-uploads): open it with a JPEG or PNG
`file_type`, send the bytes, and the chunk that completes the file
answers `complete: true`). Pass the **upload's id**, not Meta's handle:

```bash
curl -sS -X PATCH "$WA_SERVER/v1/numbers/106540352242922/profile" \
  -H "Authorization: Bearer $KEY" -H "Content-Type: application/json" \
  -d '{"profile_picture_upload_id": "up_0123456789abcdef0123456789abcdef"}'
```

The service reads the handle from the number's own record of that
upload and sends it to Meta as `profile_picture_handle`, in the same
`POST` as the other fields. The records are keyed by the upload's id and
cannot be searched by a handle, so a handle could not be checked against
the tenant and number that obtained it: `profile_picture_handle` is not a
field of the change (`422` on `body`). An upload of another tenant, of
another number, an expired one (24 hours from its start) and one that
was never made are all `404 not_found`, and Meta is not asked. An upload
that is not a JPEG or PNG, or not complete, or an id that is none, is
`422` on `profile_picture_upload_id`. Meta's pages state no picture
format or size: the types are the service's own bound, and the size
bound is the upload's (5 MiB for an image). One upload may set the
picture again; a handle Meta refuses as invalid or expired is its
`invalid_parameter`.

**The display name** is the name WhatsApp shows for the number, and a
change is reviewed by Meta first:

| Route | Body | Does |
| --- | --- | --- |
| `POST /v1/numbers/{pn}/display-name` | `{"new_display_name": "Lucky Shrub"}` | asks Meta to review the name (`POST /{pn}?new_display_name=`); `202 {"new_display_name": …}`; takes an `Idempotency-Key` |
| `GET /v1/numbers/{pn}/display-name` | | `verified_name`, `name_status`, `new_display_name`, `new_name_status`, each `null` when Meta answers none |

```bash
curl -sS -X POST "$WA_SERVER/v1/numbers/106540352242922/display-name" \
  -H "Authorization: Bearer $KEY" -H "Idempotency-Key: rename-106540352242922-1" \
  -H "Content-Type: application/json" -d '{"new_display_name": "Lucky Shrub"}'
```

- **What a request does not do.** The name changes only once Meta
  approves it (`new_name_status` `APPROVED`; the event
  `phone_number_name_updated` says so) **and** the number is registered
  again, with its two-step PIN, within 14 days of the approval: call
  `POST /v1/numbers/{pn}/register` ([Registration](#registration-and-the-two-step-pin)).
  Registering before the approval has no effect. The service does not
  register the number for you: it never holds the PIN. `verified_name`
  does not say a name is approved; `name_status` does.
- **Meta's limits are Meta's**: 10 changes per 30 days (Meta refuses the
  eleventh; the service keeps no count), and a number with Official
  Business Account status changes its name through Meta's support. The
  name is trimmed, 1 to 256 characters (the service's own bound: Meta's
  pages state none), with no control character and no bidi override or
  zero-width character (the ones that spoof a name; the joiners and
  direction marks that Persian, Indic and mixed-direction names need are
  kept): `422` on `new_display_name`, before Meta is asked. The guidelines Meta reviews
  against are its Help Center's.
- **Audited.** Each request is an audit event in the service's logs
  (action `display_name_change_requested`) with the tenant, the WABA, the
  number, your key's public id, the name's length and the outcome
  (`answered`, or `unknown` when the call may have gone through
  unanswered: read the status). The name itself is not in it.
- **`Idempotency-Key`**: a repeat under a kept key and body gets the
  first answer back, never a second review; another body under the key
  is `422 idempotency_key_reused`. A request cut by a timeout (`504`,
  `may_have_been_sent: true`) is not replayed, by the library or under
  its key: read `GET …/display-name` to see whether Meta took it.
- The picture's handle, Meta's upload session, the picture's URL and the
  upload ids are in no log line of the service.
