# Solution Partner deployments: offboarding and verification

> **Verified against meta-whatsapp-rs 42e6fd1c486feffcde54d676b7e799a618e1a94b (2026-09-25).** Also checked against Meta's
> `solution-providers/share-and-revoke-credit-lines`,
> `solution-providers/manage-system-users` and
> `webhooks/reference/account_update` pages as fetched on 2026-09-24, and
> `solution-providers/partner-led-business-verification` and
> `embedded-signup/website-optional` as fetched on 2026-09-25.
> Code: [examples/solution_partner.rs](../examples/solution_partner.rs),
> [examples/business_verification.rs](../examples/business_verification.rs),
> [examples/partner_solutions.rs](../examples/partner_solutions.rs).

The first part of this reference is [solution-partner.md](solution-partner.md).

## When a merchant leaves

Route `account_update` (signature-checked deliveries only) to one
function; what it asks of you comes back as a `PartnerAction`. First, a
removal from a Multi-Partner Solution you are not in is not yours:

```rust
let partners = info.map(|i| i.solution_partner_business_ids.as_slice());
if partners.is_some_and(|ids| !ids.is_empty() && !ids.contains(our_business)) {
    return Ok(PartnerAction::Ignored);
}
```

Meta sends `solution_partner_business_ids` only under a Multi-Partner
Solution and does not say whose business the entry id is, so nothing else
identifies you. Then:

```rust
match (&update.event, waba_id) {
    // Only YOUR app: under a Multi-Partner Solution another partner
    // uninstalling its own app is not a reason to revoke your line.
    (AccountUpdateEvent::PartnerAppUninstalled, Some(waba_id)) => {
        let ours = info.and_then(|i| i.partner_app_id.as_ref()) == Some(&es.app().app_id);
        if !ours {
            return Ok(PartnerAction::Ignored);
        }
        Ok(PartnerAction::Offboarded(
            es.offboard(waba_id, owner, vault).await?,
        ))
    }
    // Unshared, or a coexistence number disconnected (it may
    // reconnect): revoke at once either way, as Meta recommends.
    // Revocation is per business: its other WABAs lose the line too,
    // and funding it again needs an explicit opt-in (`reconnect`).
    (AccountUpdateEvent::PartnerRemoved, Some(waba_id)) => {
        let revoked = es.revoke_credit_line(waba_id, owner, vault).await?;
        let Some(info) = &update.disconnection_info else {
            return Ok(PartnerAction::Revoked(revoked)); // no reconnect grant
        };
        // Only a disconnection the merchant made earns a reconnect.
        let by_merchant = info.initiated_by == Some(DisconnectionInitiator::User);
        let why = "coexistence disconnection initiated by the merchant";
        let reconnect_granted =
            by_merchant && grant_reconnect(reservations, waba_id, why).await?;
        Ok(PartnerAction::Disconnected {
            revoked,
            reconnect_granted,
        })
    }
    // No WABA named, only its owner: revoke by business.
    (AccountUpdateEvent::PartnerRemoved, None) => match owner {
        Some(owner) => Ok(PartnerAction::Revoked(
            es.revoke_business_credit_line(owner, vault).await?,
        )),
        None => Ok(PartnerAction::Ignored),
    },
    _ => Ok(PartnerAction::Ignored),
}
```

- `waba_id` is `event.waba_id()`: for Meta's PARTNER_* events meta-whatsapp-rs takes
  it from `waba_info.waba_id` (Meta's entry id there is a business
  portfolio).
- `owner` is `waba_info.owner_business_id`. Pass it only from a
  signature-checked delivery. It is used when the vault no longer knows
  the merchant, and only if your line has records naming it; if it
  contradicts the owner recorded at onboarding, nothing is revoked.
- **`PartnerAppUninstalled` is yours only when `partner_app_id` is your
  app** (`es.app().app_id`): under a Multi-Partner Solution the other
  partners' uninstalls reach you too.
- **Every `PartnerRemoved` of your solution revokes at once**, a
  coexistence one too (with `disconnection_info`: the number changed
  device, was re-registered or went inactive, and may reconnect). That is
  the owner's decision for meta-whatsapp-rs (2026-09-25), and what Meta recommends
  for any removal. meta-whatsapp-rs itself stays passive: nothing revokes unless
  your handler calls `revoke_credit_line`. The example returns
  `PartnerAction::Disconnected` for a coexistence removal, so you can ask
  the merchant to reconnect.
- **Copied an earlier version of this example?** Its policy point for a
  coexistence disconnection (revoke now or after a grace period) is gone:
  revoke at once on every `PartnerRemoved`, and never pass
  `reshare_after_revocation` on a reconnect without a grant. meta-whatsapp-rs's
  CHANGELOG names the removed items.
- **A merchant who reconnects onboards again**, and the revoked business
  is not funded again on its own (`EmbeddedSignup::is_credit_line_revoked`).
  Because the opt-in clears the business-wide marker, the example never
  hands it out on the merchant's say-so: `grant_reconnect` writes one
  grant for the WABA and the tenant bound to it, only for a disconnection
  the merchant made (`initiated_by: USER`: a new device, a new number),
  and `reconnect`'s approval consumes it atomically before anything is
  stored. An unshared WABA, an offboarding, a `SYSTEM` disconnection
  (inactivity, enforcement) or unpaid invoices get none: funding them
  again is your staff's decision, a `grant_reconnect` by hand. A
  reconnect that fails after its approval has spent the grant; `resume`
  it with the same opt-in.

```rust
let request = fund_again(request);
es.onboard_with_approval(&request, vault, |verified| async move {
    reserve(reservations, &verified.waba_id, tenant).await?;
    if !reservations
        .delete(&reconnect_key(&verified.waba_id, tenant))
        .await?
    {
        let why = "no reconnect grant: funding this business again is your staff's decision";
        return Err(ValidationError::new("waba_id", why).into());
    }
    Ok(())
})
```

- `revoke_credit_line` marks the business revoked first (a share posted
  meanwhile then revokes what it may have made, or reports it:
  `Reconcile`), then revokes every active record naming it plus the
  recorded allocation, confirming each. It reports `revoked` and
  `already_revoked`, and is safe to repeat. One that stops part-way is
  `CreditError::RevocationIncomplete`, carrying the same report plus what
  failed, what Meta has not confirmed yet, what names no business,
  `share_pending` (the WABA's ledger shows a share with no recorded
  outcome and this call revoked no record: it may be live and not listed
  yet) and `ledger` (a ledger write that failed): repeat it when
  `is_retryable()`, otherwise check those records in Meta Business Suite.
- **A pending share Meta never lists** (a post whose answer was lost and
  that never reached Meta) keeps every revocation of the WABA at
  `share_pending`. Once someone has checked the WABA's funding in Meta
  Business Suite, clear it from your admin tool (`clear_lost_share` in the
  example). It posts nothing and holds the WABA's credit lease; it checks
  your line's records for the owner business and the WABA's
  `primary_funding_id` again, and clears nothing while a record may be
  live (`PendingShareClearance::NotCleared`, recording a record that
  funds the WABA as its allocation). A `primary_funding_id` that no
  record explains stops it too: it may be the lost share itself, applied
  while Meta's lookup does not list it yet, and meta-whatsapp-rs cannot tell it from
  the merchant's own card. `SharesFound::unexplained_funding` returns it;
  pass it back as `acknowledged_funding` only once someone has seen in
  Meta Business Suite that what pays for the WABA is not your credit
  line. Otherwise it seals who cleared it, when, and the acknowledged
  funding in the ledger (`StoredCredit::cleared_shares`); revocation and
  `offboard` then behave as if nothing had been posted. It refuses when
  nothing is pending, and needs a merchant token that still works (Meta
  serves `primary_funding_id` to it; after `PartnerRemoved` it may not,
  and a merchant who connects again stores a new one). **Operator-only**:
  never reachable from a merchant's route; `cleared_by` is the operator id
  of your authenticated staff session, not a name or an email (kept,
  sealed, as long as the WABA's credit record; `Debug` redacts it; at
  most `MAX_CLEARED_BY_CHARS` characters, nothing invisible).

```rust
let outcome = es.clear_pending_share(waba_id, admin, confirmed, vault);
Ok(match outcome.await? {
    PendingShareClearance::Cleared(_) => Clearance::Cleared, // vault.credit(waba_id) → cleared_shares
    PendingShareClearance::NotCleared(found) => match found.unexplained_funding() {
        Some(funding) => Clearance::ConfirmFunding(funding.clone()),
        None => Clearance::MayBeLive,
    },
    _ => Clearance::MayBeLive, // nothing cleared
})
```

- `offboard` revokes first and deletes the token second; if revocation
  fails nothing is deleted. The credit ledger outlives the token, so
  `PartnerAppUninstalled` and `PartnerRemoved` end revoked in either
  order. When the ledger shows a share that revocation cannot find,
  `offboard` keeps the token (`CreditError::Reconcile`), and a pending
  share it revoked nothing for keeps it too (`RevocationIncomplete`,
  `share_pending`: call again, or clear it as above); when nothing was
  ever shared, it just deletes. It marks a recorded business revoked
  even then (the owner's decision, 2026-09-25: the marker comes before any
  lookup, so no racing share survives), so funding that business later
  takes `reshare_after_revocation`.
- A merchant who disconnects in your CMS: unsubscribe with their token
  while it works, then `offboard` (`disconnect` in the example).

## Key rotation covers the ledger

The credit ledger is sealed with the vault keys and re-sealed on read.
Before dropping an old key, call `vault.rotate(&waba_id)` for **every WABA
you ever onboarded**, offboarded ones included (their ledger outlives the
token), and `vault.rotate_business(&business_id)` for each business you
revoked by business id alone, collecting failures rather than stopping
at the first (`meta-whatsapp-rs-token-vault`). A record still under a dropped key
fails with `CryptoError::InvalidKey`, and onboarding and `resume` of that
merchant with it. Revocation goes on with what it can read (an
unreadable token or credit record is skipped, an unreadable marker
replaced), but misses the allocation and any pending share recorded in
an unreadable credit record, and returns the `InvalidKey` error when
nothing readable names the business.

## Partner-led business verification

Approved **Select** and **Premier** Solution Partners only. A merchant
who ticked "no website" in Embedded Signup arrives with
`AccountUpdateEvent::PartnerClientCertificationNeeded` and cannot send
messages until you verify their business. `submit`, `submissions` and
`submissions_stream` take **your system user token** and **your**
business portfolio; `status` takes **the merchant's business token** and
their portfolio (`meta_whatsapp_rs::client::business_verification`).

Three submissions per merchant, and `submit` is never retried: look
before you submit.

```rust
let query = ListVerificationSubmissions::new().end_business_id(merchant.clone());
let previous: Vec<_> = api
    .submissions_stream(our_business, &query)
    .try_collect()
    .await?;
```

```rust
// Only a rejected, discarded or revoked submission lets you submit
// again: any other status, one Meta adds included, may still succeed.
let settled = |s: &Option<SubmissionStatus>| {
    matches!(
        s,
        Some(
            SubmissionStatus::Failed | SubmissionStatus::Discarded | SubmissionStatus::Revoked
        )
    )
};
if !previous.iter().all(|s| settled(&s.verification_status)) {
    return Ok(Submission::AlreadySubmitted);
}
if previous.len() >= MAX_SUBMISSIONS as usize {
    return Ok(Submission::MerchantMustVerify);
}
// PDF, JPEG/JPG or PNG, at most 5 MB each, one to three: checked here,
// before anything is sent.
let documents = files
    .into_iter()
    .map(|(name, data)| VerificationDocument::from_file_name(name, data))
    .collect::<Result<Vec<_>, _>>()?;
let receipt = api.submit(our_business, merchant, &documents).await?;
```

`VerificationDocument` also refuses a file whose content is not the type
its name claims. The decision comes as `account_update`
`PartnerClientCertificationStatusUpdate` (minutes, sometimes hours; a
Direct Support ticket after 24 hours without one):

```rust
AccountUpdateEvent::PartnerClientCertificationStatusUpdate => {
    let info = update.partner_client_certification_info.as_ref()?;
    let reasons = info
        .rejection_reasons
        .iter()
        .map(|r| RejectionReason::parse(r))
        .filter(|r| *r != RejectionReason::None)
        .collect();
```

`RejectionReason::parse` reads Meta's two spellings (with spaces, as in
`LEGAL NAME NOT MATCHING`, or with underscores);
`BusinessNotEligible` means the merchant can only verify on their own.
The status, with the merchant's token from the vault:

```rust
let business = client.with_token(stored.token);
let info = business.business_verification().status(merchant).await?;
Ok(info.is_verified())
```

## Multi-Partner Solutions

A solution joins a Tech Provider's app and yours: clients onboarded
through Embedded Signup configured with its id (`extras.setup.solutionID`,
`LaunchOptions::solution_id`) grant both apps the permissions it names,
and share your credit line. `meta_whatsapp_rs::client::partners` wraps
the API (`Client::partner_solutions`, `Client::migration_intents`); each
method's rustdoc says which token Meta expects.

An accepted solution cannot be declined, so read it first, with your
system user token, and accept only what you agreed:

```rust
let info = api.get(solution, &fields).await?;
let agreed = info.partners.iter().flat_map(|p| &p.data).any(|partner| {
    let ours = partner.partner_app.as_ref().and_then(|a| a.id.as_ref()) == Some(our_app);
    let messaging = partner
        .partner_permissions
        .as_ref()
        .is_some_and(|tasks| tasks.contains(&WabaTask::Messaging));
    ours && messaging
});
if !agreed {
    return Ok(false);
}
// Cannot be undone, and never retried.
api.accept(solution).await?;
```

When you do not host the solution's Embedded Signup, a client's business
token comes through the solution: their business portfolio id is in the
`account_update` webhook of their onboarding. The token is an
`AccessToken`, kept out of `Debug` and of decode errors; store it as you
store Embedded Signup's. Meta's reference calls it time-limited: when
`token.expires_at` (unix seconds) is set, keep it with the token and read
a new one before then.

```rust
let token = system
    .partner_solutions()
    .access_token(solution, customer)
    .await?;
Ok(client.with_token(token.access_token))
```

A Tech Provider moving a client to your solution sends you a migration
intent id. Read it with the client's business token, and go on
(webhooks, credit line) only once the client accepted it in Meta Business
Suite; Meta accepts for a client who does not answer within 90 days.

```rust
let info = business.migration_intents().get(intent, &[]).await?;
Ok(info.is_accepted())
```

## Not settled by Meta's pages

- Whether the two-call method also needs the system user on the WABA.
- Whether re-adding the system user is harmless (meta-whatsapp-rs repeats it on
  `resume`, as `Waba::assign_user` treats it).
- Whether the lookup of a business's shared records lists revoked ones:
  meta-whatsapp-rs reads each record's status rather than assume.
- Which `request_status` values exist besides `DELETED`: any other is
  treated as unknown (`StatusUnknown`), never as active.
- Whether the lookup lists a record, and the WABA's `primary_funding_id`
  shows it, as soon as its share returns. `resume` after a lost answer,
  and a share that raced a revocation and lost its answer, rely on it:
  that is why a lost answer is `Reconcile`, and why a revocation keeps a
  pending share it revoked nothing for incomplete.
- Whether a `PartnerRemoved` about another partner can reach your app
  outside a Multi-Partner Solution (the example filters only on
  `solution_partner_business_ids`).
- Whether a business can attach a line shared with it to other WABAs
  itself: reconcile your credit line invoice against the WABAs you
  onboarded.
- The values of a submission's `verification_status`: `SubmissionStatus`
  names the five `account_update` documents for the same submission, and
  keeps any other as `Other`.
- The format of `submitted_time` and `update_time` (kept as strings), and
  whether the submissions list counts discarded submissions among the
  three (the example counts every one it lists).
