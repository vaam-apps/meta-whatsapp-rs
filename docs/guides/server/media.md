# Service: Media

Part of [Run the service: meta-whatsapp-server](../server.md).

## Media

`POST /v1/numbers/{pn}/media` (scope `media`) uploads a
`multipart/form-data` form with `file` and `type` (the MIME type, one of
Meta's supported types) and answers `201 {"media_id": "…"}`, the id to
send in a message:

```bash
curl -sS -X POST http://127.0.0.1:8081/v1/numbers/106540352242922/media \
  -H "Authorization: Bearer $KEY" -F type=image/png -F file=@voucher.png
```

Type and size are checked first: an unsupported type is `422` on `type`,
a file over its type's limit (5 MiB for images, 16 MiB for audio and
video, 500 KiB for stickers, 100 MiB for documents) or over
`WA_SERVER_MEDIA_MAX_BYTES` `413 media_too_large`. Send `type` before
`file`: the upload is then read no further than its type allows. A
form's framing (what precedes each part's data) is read up to 16 KiB;
past it, `422` on `body`. An upload is one request, and every request
is answered within 55 s: your file must reach the service, and the
service's copy reach Meta, within that time, or the answer is `504
timeout`. A 100 MiB document needs about 15 Mbit/s for your part
alone.

### Resumable uploads

Meta's Resumable Upload API gives the **handle** a template's
`header_handle` takes, and a profile picture's `profile_picture_handle`
(through the profile's route, which names the **upload** and keeps the
handle in the service: [Profile picture and display
name](registration-and-profile.md#profile-picture-and-display-name)). It needs `WA_APP_ID`
(without it, `409 resumable_upload_not_configured`).

```bash
# 1. open it: the file's name, length and type (pdf, jpeg, jpg, png or mp4)
curl -sS -X POST http://127.0.0.1:8081/v1/numbers/106540352242922/media-uploads \
  -H "Authorization: Bearer $KEY" -H "Idempotency-Key: offer-header-1" \
  -H "Content-Type: application/json" \
  -d '{"file_name": "offer.png", "file_length": 12, "file_type": "image/png"}'
# → 201 {"upload_id": "up_…", "file_offset": 0, "complete": false, …}

# 2. send the bytes from file_offset (the whole file in one chunk is usual)
curl -sS -X POST "http://127.0.0.1:8081/v1/numbers/106540352242922/media-uploads/$UPLOAD_ID?file_offset=0" \
  -H "Authorization: Bearer $KEY" -H "Content-Type: application/octet-stream" \
  --data-binary @offer.png
# → 200 {"file_offset": 12, "complete": true, "handle": "2:…"}

# 3. after a timeout or a lost connection, ask where Meta is, and resume
curl -sS http://127.0.0.1:8081/v1/numbers/106540352242922/media-uploads/$UPLOAD_ID \
  -H "Authorization: Bearer $KEY"
```

The `upload_id` is the service's, for that number only: another
tenant's, another number's or an expired one is `404` and Meta is not
asked. Keep the **handle** from the answer that completes the file: the
service keeps it, for the status to answer again, 24 hours from the
start. Bounds, all checked before Meta is asked: the length from 1 byte
to its type's limit in Meta's media table (5 MiB for an image, 16 MiB
for a video, 100 MiB for a document) and `WA_SERVER_MEDIA_MAX_BYTES`
(`413 media_too_large`); a chunk of at least a byte, from an offset
before the end and no further than the declared file's end (`422` on
`file_offset` or `body`, `413`); each chunk holds one of the tenant's
media slots (`429` past its share). A chunk is not replayed: after a
`504 timeout` it may have arrived, so read the status and resume from
the offset it gives. Meta's pages state no chunk size, no total size and
no lifetime for a session or a handle: the limits are the service's.

### Converting on upload

With `WA_SERVER_MEDIA_CONVERTER=ffmpeg` (a build with the `ffmpeg`
feature and an `ffmpeg` installed), an upload may send a `convert` field
instead of `type`: `ogg_opus` (a voice message), `static_sticker`,
`animated_sticker`, `jpeg` or `png`. The file is converted and **the
converted file** is uploaded, as the format's type and named after your
file with the format's extension:

```bash
curl -sS -X POST http://127.0.0.1:8081/v1/numbers/106540352242922/media \
  -H "Authorization: Bearer $KEY" -F convert=ogg_opus -F file=@recording.wav
```

The file's own bytes say what it is; media the converter does not read
is `422` on `file`. A converter that is missing, past its 20 s, or
killed is `502 media_conversion_failed` (retryable only after a
timeout), and nothing was sent to Meta. Without a converter configured
nothing changes: `convert` is an unknown field (`422` on `body`), and a
type Meta does not take is `422` on `type`.

Uploads and whole-file downloads share `WA_SERVER_MEDIA_CONCURRENCY`
slots on a replica, streamed downloads `WA_SERVER_MEDIA_STREAMS`, and
one tenant holds half of either at most: past its share, the next
transfer is `429 too_many_requests` (`Retry-After: 1`) before its body
is read or Meta is asked. Retry it once one of yours has finished.

`GET /v1/numbers/{pn}/media/{media_id}` downloads a file (an upload's or
a received message's), verified against the SHA-256 Meta reports, and
answers it with Meta's MIME type, `X-WA-SHA256` (hex), `Content-Disposition:
attachment` and a sandboxing `Content-Security-Policy` (a customer's
HTML or SVG never runs as a page). By default the whole file is read,
verified, and only then answered: at most `?max_bytes=` (default and
cap 16 MiB; more is `413 media_too_large`), and a mismatch is `502
integrity` with not one byte of the file. With `?stream=true` (up to
`WA_SERVER_MEDIA_MAX_BYTES`) the bytes are forwarded as they arrive, one
chunk behind, and a mismatch **aborts the connection** before the last
chunk: the body never ends cleanly (curl: "transfer closed with
outstanding read data remaining", or "Empty reply from server" for a
small file). Write the bytes somewhere temporary and use them only once
the body ended cleanly. `DELETE /v1/numbers/{pn}/media/{media_id}`
deletes an upload.

**A media id is the number's.** It is digits (`422` on `media_id`
otherwise). Both routes ask Meta with `phone_number_id={pn}`, so Meta
acts only on that number's media, and a deletion first checks the id is
that media (an id names any Graph object a token reaches: a flow, a
group). Another number's media id, another tenant's included, answers
`404 not_found`, exactly like one that does not exist.

**A file your customer sent.** Meta documents that check for media
uploaded on the number, not for a media id that arrived by webhook
([OPEN_QUESTIONS.md](../../../OPEN_QUESTIONS.md) #43). So the service
remembers the media id of each image, video, audio, document or sticker
a customer sent (an edit into one included) with the event it recorded
for your tenant (`message_received`, the `id` of the message's media
object), and:

- a media id received **on this number, for your tenant**, downloads
  with `GET /{media_id}` and no `phone_number_id`, with your number's
  token, through the same checks (Meta's host only, `max_bytes`, the
  SHA-256). Download it from the number that received it. A deletion of
  it keeps the check;
- a media id received **anywhere else** (another number of yours,
  another tenant's number, or this number before it came under your
  tenant) answers `404 not_found` for a download and a deletion, and
  the service asks Meta nothing (so it answers sooner than Meta's check
  would: its timing tells a caller that an id it already holds was
  received elsewhere in the deployment, and nothing more; design D78);
- any other id (an upload's, or one received before your deployment ran
  this release, or longer ago than `WA_SERVER_OUTBOX_RETENTION`, 7 days
  by default: about as long as Meta keeps it) keeps the check.

A received file that answers `404` from the number that received it,
within those days, is worth reporting: Meta's behaviour for received
media under the check is still to be confirmed against its live API
(#43).
