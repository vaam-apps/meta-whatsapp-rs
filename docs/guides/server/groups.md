# Service: Groups

Part of [Run the service: meta-whatsapp-server](../server.md).

## Groups

A number's WhatsApp groups (roadmap M5f; Meta's `groups/reference` and
`groups/webhooks` pages, and `analytics` for the group analytics). Scope
`groups`, on a number of the key's tenant, with the WABA's token. Sending
a message *to* a group is a send (`POST /v1/numbers/{pn}/messages` with a
`group_id` recipient, scope `send`); these routes manage the group.

| Route | Does |
| --- | --- |
| `POST /v1/numbers/{pn}/groups` | ask Meta to create a group (`subject`, `description?`, `join_approval_mode?`: `approval_required` or `auto_approve`); **`202` with Meta's `request_id`**; takes an `Idempotency-Key` |
| `GET /v1/numbers/{pn}/groups` | the number's active groups (`?limit=` 1 to 1,024, `after`, `before`): `{data: [{id, subject, created_at}], next_after, previous_before}` |
| `GET`, `PATCH`, `DELETE /v1/numbers/{pn}/groups/{group_id}` | read (`?fields=`: the six scalar fields by default), change the `subject` and/or `description` (`204`), delete the group (`204`; the participants and the business are removed: there is no call to leave a group) |
| `PUT /v1/numbers/{pn}/groups/{group_id}/picture` | replace the group's picture: `multipart/form-data` with one field, `file`, a square JPEG (`204`); see below |
| `GET`, `POST /v1/numbers/{pn}/groups/{group_id}/invite-link` | the invite link; replace it (every previous link stops working) |
| `GET /v1/numbers/{pn}/groups/{group_id}/participants` | the participants (`wa_id`, `user_id`, `parent_user_id`, `username`) and their count |
| `POST /v1/numbers/{pn}/groups/{group_id}/participants/remove` | remove 1 to 8 participants, each by exactly one of `phone` (E.164 with its `+`), `wa_id` (digits, as the list shows it) or `user_id` (a BSUID); `{partial}` is `true` when Meta says some were not removed |
| `GET /v1/numbers/{pn}/groups/{group_id}/join-requests` | the open join requests (`after`, `before`) |
| `POST /v1/numbers/{pn}/groups/{group_id}/join-requests/approve`, `…/reject` | `{join_request_ids}`, 1 to 100: `{done, failed: [{join_request_id, reasons}], reasons}`; a partial success is a `200` |
| `GET /v1/numbers/{pn}/groups/{group_id}/analytics?start=&end=&metrics=` | the group's analytics, a day a point: `start` (RFC 3339) at most 90 days back, `metrics` among `SENT`, `DELIVERED`, `READ`, `PARTICIPANTS_JOINED`, `PARTICIPANTS_LEFT` |

**A group is the number's, or it does not exist** (design D150). Meta
creates a group asynchronously: the answer to the creation is a
`request_id`, and the group's id and invite link arrive in a
`group_lifecycle_update` event (`group_updated` in `/v1/events`, type
`group_create`, with that `request_id`). The service keeps its own record
of the groups each number holds, and that event is what writes it (a
`group_delete` event removes it, and a creation or a deletion that failed
changes nothing); so does every page of `GET …/groups`, which is how to
adopt a group created before the service, or whose event was missed.
Every route on a group id looks it up in those records **before the
tenant's token is opened**: another tenant's group, another number's, one
the service has not seen and an id no group has are all `404 not_found`
(with nothing asked of Meta), so a lookup of a group made by hand for
another tenant tells nothing. Until its event arrives (or the number is
listed), a group you just asked for is `404` too; wait for the event, or
list. A number that moves to another tenant keeps its groups' records
under the old tenant: list its groups to make them the new one's.

**The records go with the binding** (roadmap M5f3; design D380-D382).
When a WABA is unbound (a tenant disconnecting it, the tenant's
deletion, the operator's `DELETE /v1/admin/wabas/{waba_id}/binding`,
Embedded Signup's offboarding), the service deletes the records of its
numbers' groups, and the index it keeps of them (the namespaces
`wa.server.group` and `wa.server.group.index`: after it no key of either
names the number); another number's records are untouched. A purge that
fails after the unbinding is logged (`warn`, target
`meta_whatsapp_server::api::groups`, the WABA's id) and does not undo it;
the operator finishes it with `DELETE
/v1/admin/numbers/{phone_number_id}/group-records` (admin key; `200
{"deleted": n}`, `404` for an id that is not digits; idempotent; audited
`group_records_purged`). The route takes only a number that is **not
bound**: for a number still bound to a tenant it answers `409
number_still_bound` and deletes nothing, because deleting a bound number's
records is a deletion no other operator action performs and irreversible
deletion is the owner's decision (design D382; unbind the WABA to purge,
or allow the route for bound numbers, which is the owner's call). The
records are the service's notes, not Meta's data: no group is deleted at
Meta.

**The picture** (roadmap M5f2; Meta's `groups/reference`, "Update group
settings") is a form of one field, `file`: a JPEG of at most 5 MiB, square,
at least 192 by 192 pixels. The service judges the bytes, never the
part's name or declared type: the file must start as a JPEG and its frame
header (the only part of the image it reads; it decodes nothing) must say
width equals height and at least 192. Otherwise it is `422 invalid_request`
on `file`; a file over 5 MiB is `413 media_too_large`, the body read no
further than that bound and the form's framing (as an upload's); any other
field, a second `file` or a body that is not a form is `422` on `body` or
`file`. None of these asks Meta anything. The route is held to the media
uploads' transfer slots (`WA_SERVER_MEDIA_CONCURRENCY`, a tenant's half at
most): the slot is taken after the group is found and before the body is
read, and a tenant with its share busy gets `429 too_many_requests`. The
group is found first (above): a picture for a group the number does not
hold is `404` before the vault is read, the slot taken or the body read.
It takes no `Idempotency-Key`: setting the same picture twice leaves the
same state. `204` means Meta was asked and accepted the request; whether it
applied the picture arrives in a `group_settings_update` event. A file that
passes the service's checks can still be refused by Meta (a corrupt image,
say): that is Meta's code and the service's kind for it, never Meta's text.
The 5 MiB bound is the library's; Meta's page says "5MB", so a file
between 5,000,000 and 5 MiB bytes is Meta's to refuse (its code, the
service's kind), not the service's.

What the service does not do, each a route away: pin and unpin a message,
add participants (Meta: they join through the invite link), delete the
invite link, leave (Meta documents no call; `docs/parity.md` row 78).

**What reaches a log.** A participant's phone number, BSUID or username and
a join request's id are in the answer that returns them and nowhere else:
an error carries Meta's code and the service's kind, **never Meta's text**
(it may quote them), and the changes' `audit` events hold counts and
outcomes only (`group_creation_requested`, `group_settings_updated`,
`group_picture_set`, `group_deleted`, `group_invite_link_reset`, `group_participants_removed`,
`group_join_requests_approved`, `group_join_requests_rejected`, with the
tenant, the WABA, the number's id, the key's id, `users`, `done`,
`failed` and `outcome`, `unknown` when the call may have gone through
unanswered). The invite link is a credential: it is in the answer to its
two routes and in no log. A group's id embeds the business number and is
in none of the service's own lines; the library's debug line for a Graph
request names the path it calls, so at `debug` it is in that one.
