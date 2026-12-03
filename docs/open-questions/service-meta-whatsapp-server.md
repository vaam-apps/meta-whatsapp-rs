# Open questions: Service (meta-whatsapp-server)

Part of [Open questions](../../OPEN_QUESTIONS.md). The other sections are on
the other parts.

## Service (meta-whatsapp-server)

Found in the review of milestone M1b (43), and with Meta's account
model evolution (46).

43. **Media received by webhook, and the `phone_number_id` check.** The
    service's media routes ask Meta with `phone_number_id={pn}`, so that
    Meta acts only on that number's media and one tenant cannot reach
    another's files when one token reaches both tenants' numbers
    (`reference/media/media-api`). Meta documents that check for media
    *uploaded* on the number only. If Meta also refuses media a customer
    sent to the number (a media id received by webhook), the M2 inbox
    cannot fetch customers' files through the service: they answer `404`
    like another tenant's.
    Until M2e: every media id went through the check; nothing exempted
    a received one (since M2e: "Built", below).
    Planned remedy: exempt a media id the service itself recorded as
    received on that tenant's number (from M1c's events), and ask Meta
    for it without `phone_number_id`. M1c records inbound events now; the
    remedy is a follow-up still to do before M2. Before M2 relies on
    either behaviour, a live check with a real received media id must say
    which one Meta has.

    **Decided 2026-09-26 (coordinator, owner's delegation):** adopt the
    planned remedy in M2: a media id the service itself recorded as
    received on the tenant's number is asked from Meta without
    `phone_number_id`, and every other id keeps the check. It is safe
    whichever way Meta behaves, since it widens the route only to ids the
    tenant's own events carried; the live check with a real received media
    id still says which behaviour Meta has. Swappable: the exemption is
    one lookup. Roadmap M2e.

    **Built 2026-11-02 (roadmap M2e; its choices D77–D79 decided by the
    coordinator under the owner's delegation, swappable):** the outbox
    keeps beside each `message_received` row the media id its customer
    sent (`wa_server_events.media_id`, migration 7). A media id recorded
    on the caller's own number, routed
    to its tenant, from the number's binding epoch on, is downloaded with
    `GET /{media_id}` and no `phone_number_id` (the binding read again
    first); one recorded anywhere else (another number or tenant, an
    operator-only row, before the epoch) is `404` with nothing asked of
    Meta, for a download and a deletion, whatever Meta's check would have
    answered; an id never recorded keeps the check, and a deletion always
    does. So the route is safe whichever way Meta behaves for the ids the
    service saw; for an id it never saw (purged, or from before the
    release), it is what M1b was.

    **The live check is still to run** (nothing here calls Meta's API).
    The owner or the coordinator runs it once, with a test number of a
    WABA they control and its token, and records the four answers here:
    1. send the number an image from a phone; read its media id from the
       service (`GET /v1/events?types=message_received`:
       `data.message.image.id`) or from the webhook;
    2. `GET https://graph.facebook.com/v25.0/{media_id}?phone_number_id={pn}`
       with the token, `{pn}` the receiving number: `200` (Meta's check
       admits received media) or a refusal (it is what M2e works around);
    3. the same without `phone_number_id`: `200` expected (Meta's
       documented call; what the service now sends);
    4. the same with `phone_number_id` of **another** number the token
       reaches: a refusal means the M1b check alone protected received
       media too; a `200` means it did not, and M2e's local refusal is
       what keeps one tenant from another's customers' files;
    5. through the service, `GET /v1/numbers/{pn}/media/{media_id}` with
       the receiving tenant's key: `200`, the file verified.

<!-- 46 follows 43 in this section: a list of its own. -->

46. **A number under several Messaging Accounts.** Meta's account model
    evolution (`account-model-evolution`, phase 1 from H2 2026) splits a
    WABA in two: the Messaging Account keeps the WABA's id and holds its
    templates, billing and webhook subscriptions; a new WhatsApp account
    (WAAC) holds the phone number. One number can then belong to
    several Messaging Accounts: one per partner, or one per billing
    currency (`account-model-evolution/messaging`). The service binds a
    WABA id, today a Messaging Account id, to one tenant, and stores
    each number under exactly one binding (`wa_server_numbers` is keyed
    by `phone_number_id` alone). Two Messaging Accounts of one deployment
    that share a number cannot both hold it: attaching the second moves
    the number to it when the same tenant holds the first, and is refused
    when another tenant does (design D4).
    Options: keep one Messaging Account per number in a deployment (as
    built; design D37 records it, and from M5c5 its sends carry the
    binding's id), or key numbers by `(waba_id, phone_number_id)`, so one
    number can serve several bindings, each with its own billing, and
    route an inbound event by the Messaging Account its webhook names (a
    primary-key migration of stored data, and a routing rule for events
    Meta has not documented yet: its phase 2, H1 2027, adds a
    `whatsapp_account` webhook topic).

    **Left open on 2026-10-26:** the alternative to today's rule is a
    primary-key migration of stored data, which the owner's delegation
    leaves to the owner, and its routing depends on webhooks Meta has not
    published. Today's rule stays (design D37), with its cost: Meta keeps
    templates per Messaging Account, so after a same-tenant move the
    number's sends find only the new account's templates. Roadmap L16b
    reads the phase 2 webhooks either way.
