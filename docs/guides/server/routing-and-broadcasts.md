# Service: Conversation routing and broadcasts

Part of [Run the service: meta-whatsapp-server](../server.md).

## Conversation routing

One scope, `routing` (roadmap M5l, design D220; the name is **pending the
owner's confirmation before the first release**). A key minted before M5l
does not carry it, and neither `send` nor `inbox` grants it: a pass, a take
and a release hand a customer's conversation to another responder, so mint
a key for these routes on purpose. Each route is one of the library's
thread control calls, made with the WABA's token (design D220–D225, decided by the
coordinator on 2026-11-06 under the owner's delegation, each swappable).

| Route | Does |
| --- | --- |
| `GET /v1/numbers/{pn}/routing-roles` | the roles the number's business holds, `{"roles": ["customer_service", "escalation"], "is_standby": false}`; Meta's order, which means nothing; empty is a success |
| `POST /v1/numbers/{pn}/thread-control/pass` | pass the thread with a user: `{"user": {…}, "target_role": "ai_agent", "metadata": "…"}` (`target_role` and `metadata` optional) |
| `POST /v1/numbers/{pn}/thread-control/take` | take it, the escalation partner only: `{"user": {…}, "metadata": "…"}` |
| `POST /v1/numbers/{pn}/thread-control/release` | release it to idle: `{"user": {…}}` |

The three actions answer `200 {"request_id": "…"}` (Meta's, for its
support) and take an `Idempotency-Key`. Nothing is sent back to the caller
about the new owner: the new owner hears of a pass on its `control_passed`
event and the previous owner of a take on `control_taken` (both are tenant
events, `thread_control_changed`), and a release has no event. **No call
reports who owns a thread**, here or at Meta.

What the service checks before Meta is asked, each refusal sending
nothing:

- **The user is named one way** (D222): `user` holds exactly one of
  `phone` (E.164 with its `+`), `wa_id` (digits) and `user_id` (a
  business-scoped user id, Meta's preferred identifier; a parent BSUID is
  refused). Prefer `user_id`, first, and never key a person by phone number alone;
  nothing is stored keyed by the user. A group is refused.
- **A pass names a role, never an app.** `target_role` is one of `ai_agent`,
  `ctwa`, `customer_service`, `escalation`, `marketing`, `utility` (spelled
  so; anything else is `422 target_role`); without it the pass goes to the
  escalation partner, which therefore cannot make one. The business that
  owns the number configures who holds a role, so a pass cannot reach
  another tenant's app. `ai_agent` needs Meta Business Agent on the
  account, and Meta judges that.
- `metadata` is at most 2,000 characters. It is free text for the new (or
  previous) owner; the service logs and audits none of it.
- Another tenant's number is `404`, before the token is read.

Meta decides the rest, and answers with its code: a pass needs the caller
to own an active thread (not an idle one, not another responder's); a take
by a caller that is not the escalation partner is Meta's `2494191`
(`502 unknown`, the code in `error.graph.code`); a release of an idle
thread succeeds; `100` says the account is not enrolled for thread control
or routing, or the user is not one the number has talked to. **Meta's
texts are not in the answer or the logs of an action** (they may quote
the user); the roles read keeps them. The business must have accepted
Meta's Business Agents and Platform Terms of Service in Meta Business
Suite for thread control to work; **no call of the service does it**, and
nothing here is a legal act.

None of the three is retried: a timeout is `504 timeout` with
`may_have_been_sent`, and the thread may have changed hands. With an
`Idempotency-Key`, repeating the request answers the first answer and
sends nothing (D223). Each action is an audit event (`thread_passed`,
`thread_taken`, `thread_released`: the key, the tenant, the WABA, the
number and, for a pass, the role), with an outcome `answered` or
`unknown`, **never the user or the `metadata`**.

**Your own actions are recorded** (roadmap M5l2, design D390 to D393,
an implementer's proposals): Meta tells the caller nothing of its own
pass, take or release, so once Meta *answers* success the service writes
it to the inbox's thread owner state, the one the webhook pipeline
records handovers into. After a pass, a free-form reply to that user is
`409 thread_owned_elsewhere` with no request to Meta; after a release it
goes on to Meta's window check; after a take (the escalation partner's)
it goes. The user may be named by phone number even when the inbox keys
the conversation by BSUID: the record goes under the conversation a
handover for the same user would be recorded under (the identity links the
inbox keeps, else a synced contact's BSUID, else the phone number), never
under the phone number alone. A refusal, a timeout (`504`,
`may_have_been_sent`) or any failure records nothing: if you cannot tell
whether a pass went through, the inbox keeps believing what it believed
(a reply it lets through into a thread another app owns is refused by
Meta; blocking a reply this app may send is the worse mistake), until a
`messaging_handovers` event, the customer's next message or 24 hours
settle it. The record is dated to the second: a handover event of the
same second or later wins over it. A record the store cannot take does not
fail the action (it went through); the service logs it at `warn` without
the user. Standby copies and handovers reach you as events either way.

## Broadcasts

One scope, `broadcasts` (roadmap M5k, slice 1; design D420–D427, the coordinator's
decisions of 2026-11-07, each swappable; the name is **pending the owner's confirmation
before the first release**). A key minted before it does not carry it, and
`send` does not grant it: one call sends to up to a thousand people, so
mint a key for these routes on purpose. A broadcast is a **template** sent
to many people from one of the tenant's numbers, queued by the call and
sent by the service's workers at the number's rate.

| Route | Does |
| --- | --- |
| `POST /v1/numbers/{pn}/broadcasts` | queue a broadcast: `{"template": {"name": "spring_sale", "language": {"code": "en_US"}, "components": […]}, "recipients": [{"phone": "+16505551234"}, {"user_id": "US.13491208655302741918", "components": […]}]}`; `202` with the broadcast (below); an `Idempotency-Key` makes the whole call one broadcast |
| `GET /v1/numbers/{pn}/broadcasts/{broadcast_id}` | its state and counts |
| `POST /v1/numbers/{pn}/broadcasts/{broadcast_id}/cancel` | stop it before its next send |

```json
{"id": "bc_6dba47524aaa6ad894ab2cb887c0243a", "phone_number_id": "106540352242922",
 "state": "running", "created_at": "2026-11-07T18:00:00Z", "recipients": 300,
 "queued": 120, "sent": 170, "failed": 8, "unknown": 2, "limited": 0,
 "failures": {"marketing_opted_out": 7, "template_paused": 1}}
```

**Who.** A person is named by `phone` (E.164 with its `+`), by `user_id` (a
business-scoped user id) or by both (Meta then uses the phone number);
prefer the BSUID and never key a person by phone number alone. A person's
own `components` replace the template's for them (their parameters); a
repeated phone number or BSUID is one person (the first entry wins).
Every message is checked as `POST …/messages` checks a template send,
before anything is queued: a refusal is `422` on `recipients`,
`recipients[i]` (the person) or the template's own fields, and nothing is
queued. A template naming a catalog is refused (`422 template`).

**The state.** `queued` (waiting for a worker, or for its retry),
`running`, `completed` (every person was sent to, refused or is
`unknown`), `cancelled` and `stopped` (given up after five retries, for a
number whose token cannot be used or a store that keeps failing: the people
left are in `queued`). `failed` counts Meta's refusals and `failures` says
which, by the service's error code of the refusal (`marketing_opted_out`
for a person who stopped marketing messages, `template_paused`,
`reconnect_required`, …), never by Meta's text. The service keeps no
opt-out or block list of its own: Meta's refusals are the rules, and the
rest of the broadcast goes on past one (an account-level refusal, an
authentication or payment error, stops the pass instead).

**The rate** (D421). Each number is held to `WA_SERVER_BROADCAST_RATE`
messages a second (10 by default; Meta's own default throughput is 80),
booked in the shared store before every send: several replicas, several
workers and several broadcasts on one number together never pass it, as
long as the replicas' clocks agree (NTP). It does not count the sends of
`POST …/messages`. A tenant has at most `WA_SERVER_BROADCAST_MAX_CONCURRENT`
broadcasts queued or running (`429 too_many_requests` with `Retry-After`
past it; a settled or cancelled broadcast frees its place), and one of at
most `WA_SERVER_BROADCAST_MAX_RECIPIENTS` people.

**At most once** (D422). Each person has a marker written before the
request and read by whoever takes the broadcast over after a restart or a
crash. A send that timed out, and one a replica died in the middle of, is
`unknown`: it is **never sent again**, here or by the client. Reconcile the
`unknown` ones with the message status events: every message of a
broadcast carries `wa-broadcast:<id>` as its `biz_opaque_callback_data`
(tenant events, [Receiving Meta's webhooks](webhooks-in.md#receiving-metas-webhooks)), so
a status finds its broadcast. The residual is a person who never got the
message, never a second message. A number whose token cannot be used
(disconnected, `reconnect_required`, unbound) fails the first person it
reaches as `reconnect_required` and waits with the others for the retries;
reconnect it and a later retry sends them.

**Cancel** stops the sends not yet past their last check (a send already
in flight goes out), answers the broadcast as it stands, and a repeat is
harmless. It needs no token: a tenant whose token expired can still cancel.

**A broadcast is its tenant's or it does not exist** (the design's M5.2):
another tenant's id, another number's, one never made and one that is not
an id are the same `404`. A number handed to another tenant brings none of
the first tenant's broadcasts with it, and their queued sends find no token.

**What is stored and what is logged.** The people and the parameters are
kept as the call gave them, in the service's key/value store, until the
broadcast settles and 30 days after; no answer, log line, audit event or
error holds a person, a parameter or a message (Meta's texts are withheld
from the workers' logs: a refusal may quote the person). Each create and
each cancel is an audit event (`broadcast_created`, `broadcast_cancelled`:
the key, tenant, WABA, number, the broadcast's id and how many people).
There is no new table: the jobs and the pacer are the bot crate's, in the
backend's key/value store (`wa.bot.jobs*`, `wa.bot.pacer`) beside the
service's three (`wa.server.broadcast*`).

Not offered yet: a time to send at, a list of a tenant's
broadcasts, a rate per tenant (the setting is the deployment's, for each
number), following a throughput upgrade, and the per-user marketing limit
(`131049`) arriving as a status event (one in a send's own answer is
marked). A deleted tenant's queued broadcasts stop for want of a token.
