# Embedded Signup as a Solution Partner: offboarding and verification

Part of [Embedded Signup: merchants connect their own number](../embedded-signup.md).

**When a merchant removes you** (`AccountUpdateEvent::PartnerRemoved`):
messaging on the WABA is blocked, its owner can no longer be read, and
Meta recommends revoking the credit line at once:

```rust
let waba_id = event.waba_id().ok_or(…)?; // waba_info.waba_id for Partner* events
let owner = update.waba_info.as_ref().and_then(|i| i.owner_business_id.as_ref());
let report = es.revoke_credit_line(waba_id, owner, &vault).await?; // report.revoked, report.already_revoked
```

- It marks the business revoked in the vault first (replacing a marker it
  cannot read: a marker only makes onboarding stricter), before looking
  anything up, then revokes every active record of your line naming the
  business, plus the allocation recorded at onboarding, confirming each
  with `request_status`; records already `DELETED` are skipped, one naming
  another business is never touched, and one naming no business is
  reported rather than revoked blindly. Every record is tried, and a
  marker that cannot be written does not stop the `DELETE`s. What is left
  undone is `CreditError::RevocationIncomplete`, carrying the report and
  the failed, unconfirmed and unattributed records, `share_pending` (the
  WABA's ledger shows a share whose outcome is unknown and this call
  revoked no record: call again; if it keeps revoking nothing, check the
  WABA's funding) and `ledger` (a ledger write that failed; a repeat
  writes it again): repeat the call when it `is_retryable()`, otherwise
  check those records in Meta Business Suite. Safe to repeat.
- The owner comes from what onboarding recorded (the token record, else
  the credit ledger, else the business Meta's own record of the recorded
  allocation names, which is then written into the ledger); the
  webhook's `owner_business_id` is used only when none of these exists,
  and only if your line has records naming it (so an id that is not your
  customer's marks nothing; when that check fails, it is marked once the
  revocation's own lookup finds records naming it). If it contradicts the
  record nothing is revoked.
- **Revocation is per business**: every WABA of that business shared with
  you loses the line. `es.revoke_business_credit_line(&business_id,
  &vault)` revokes from a business id alone, for a `PartnerRemoved` that
  names no WABA.
- **Revoke at once on every `PartnerRemoved` of your solution**,
  including a coexistence one (with `disconnection_info`: a number that
  changed device, was re-registered or went inactive, and may reconnect).
  That is the owner's decision for meta-whatsapp-rs (2026-09-25), and what Meta
  recommends for any removal; no grace period. meta-whatsapp-rs stays passive:
  nothing revokes unless your handler calls `revoke_credit_line`. A
  merchant who reconnects runs Embedded Signup again, and the revoked
  business is refused (`CreditError::Revoked`) until that onboarding says
  `.reshare_after_revocation()`: funding them again is your decision, per
  onboarding, but business-wide in effect: a successful re-share clears
  the business's revocation marker, so its other WABAs are no longer
  refused either. Gate it: the skill's example returns
  `PartnerAction::Disconnected` for a coexistence removal and, only when
  the merchant made the disconnection (`initiated_by: USER`), writes one
  reconnect grant for that WABA and its tenant, which its `reconnect`
  consumes in the approval before anything is stored; an unshared WABA,
  an offboarding, a `SYSTEM` disconnection (inactivity, enforcement) or
  unpaid invoices get none, and funding them again is your staff's call.
- **A share whose answer was lost and that Meta never lists** keeps every
  revocation of the WABA at `share_pending`, and `offboard` from deleting
  the token. When someone has checked the WABA's funding in Meta Business
  Suite and the share is not there, clear it:
  `es.clear_pending_share(&waba_id, cleared_by, None, &vault)`. It posts
  nothing and holds the WABA's credit lease (`CreditError::Busy` while a
  share runs). It checks Meta first: your line's records for the owner
  business and the recorded allocation, each with its `request_status`,
  and the WABA's `primary_funding_id` (with the merchant's stored token).
  An active record, one whose status Meta does not document, or one the
  lookup returns naming no business clears nothing
  (`PendingShareClearance::NotCleared`, with what was found; a record
  funding the WABA is recorded as its allocation, which the next
  revocation revokes). Any active record of the business stops it, also
  one funding another of its WABAs: Meta does not say which WABA a record
  funds. A `primary_funding_id` that no record explains stops it too
  (`SharesFound::unexplained_funding`): it may be the lost share itself,
  applied before Meta's lookup lists it, and meta-whatsapp-rs cannot tell it from
  the merchant's own card. Look at what pays for the WABA in Meta
  Business Suite; only when it is not your credit line, call again with
  that id as the third argument. Otherwise the flag is cleared and who
  cleared it, when, and the acknowledged funding are sealed in the ledger
  (`StoredCredit::cleared_shares`); revocation and `offboard` then behave
  as if nothing had been posted. It refuses when nothing is pending.
  Meta documents no delay after which a share that went through is
  listed: let time pass since the pending share before clearing it.
  It is an operator's call: never route it from a handler a merchant can
  reach, and pass the operator id of your authenticated staff session as
  `cleared_by`, not a name or an email (it stays, sealed, as long as the
  WABA's credit record; meta-whatsapp-rs never logs it and `ClearedShare`'s `Debug`
  redacts it). It is refused when blank, longer than 256 characters, or
  containing control, format or line separator characters. It needs a
  merchant token that still works: after `PartnerRemoved` it may not, and
  then nothing is cleared (the funding read is what tells a lost share
  from nothing). A merchant who connects again stores a new token, after
  which the clearance works; until then revocations of that WABA keep
  answering `share_pending`. There is no other call, and a hand edit of
  the sealed record makes it unreadable: ask the meta-whatsapp-rs maintainers.
- `es.offboard(&waba_id, owner, &vault)` revokes the same way and then
  deletes the token (§9). The credit ledger outlives the token, so
  `PartnerAppUninstalled` and `PartnerRemoved` end with the line revoked
  in either order. When nothing names the business and the ledger shows
  nothing was ever shared, there is nothing to revoke and the token is
  deleted; when the ledger shows a share that revocation cannot find (or
  cannot be read), the token is kept (`CreditError::Reconcile`): check in
  Meta Business Suite, then `vault.delete` it yourself. A pending share
  the revocation revoked nothing for keeps the token too
  (`RevocationIncomplete` with `share_pending`: call `offboard` again, or
  clear the share as above). A business recorded for the WABA is marked
  revoked even when nothing was ever shared with it (a WABA onboarded in
  Tech Provider mode, say): the marker comes before any lookup, which is
  what stops a racing share from surviving. The owner decided to keep
  that on 2026-09-25; the cost is that onboarding that business in
  Solution Partner mode later takes `.reshare_after_revocation()`.

The lower-level calls (`CreditLines::share`, `attach`,
`receiving_credential`, `primary_funding`, `allocations_for`,
`revoke_for_business`, `allocation_status`) are in
`meta_whatsapp_rs::client::credit_lines`, with the token each needs in their rustdoc.

Not settled by Meta's pages (the code's choice in brackets): whether the
share-then-attach method also needs the system user on the WABA [not
added]; whether adding the system user again is harmless [repeated on
`resume`]; whether the lookup lists revoked records [each record's
`request_status` is read]; whether a business can attach a line shared
with it to other WABAs itself [not controlled: reconcile your credit line
invoice against the WABAs you onboarded]; whether the lookup lists a
record, and the WABA's `primary_funding_id` shows it, as soon as its share
returns [assumed: `resume` after a lost answer posts again when neither
shows anything, and a share that raced a revocation and lost its answer
is found by the lookup; were either to lag, a share could be posted
twice, or survive, which is why a lost answer is `Reconcile` and a
pending share the revocation revoked nothing for keeps it incomplete];
whether a `PARTNER_REMOVED` about another partner can reach your app [the
skill's example ignores one whose `solution_partner_business_ids` does not
list your business; Meta sends that list only under a Multi-Partner
Solution, and does not say whose business the entry id is].

### Partner-led business verification

Approved **Select** and **Premier** Solution Partners can verify a
merchant's business for them, with the merchant's documents
([partner-led-business-verification](https://developers.facebook.com/documentation/business-messaging/whatsapp/solution-providers/partner-led-business-verification)).
A merchant who ticked "My business does not have a website" in Embedded
Signup needs it: their onboarding's `account_update` is
`PARTNER_CLIENT_CERTIFICATION_NEEDED`, and they cannot send messages until
their business is verified. The calls are in
`meta_whatsapp_rs::client::business_verification`:

| Call | Business portfolio | Token |
| --- | --- | --- |
| `submit(&your_business, &merchant_business, &documents)` | yours in the path, the merchant's as `end_business_id` | your system user's (an admin of your portfolio, `business_management`) |
| `submissions` / `submissions_stream` (optionally `ListVerificationSubmissions::end_business_id`) | yours | your system user's |
| `status(&merchant_business)` (`verification_status`) | the merchant's | the merchant's business token, from the vault |

```rust
use meta_whatsapp_rs::client::business_verification::VerificationDocument;

let document = VerificationDocument::from_file_name("bank_statement.pdf", bytes)?;
let receipt = client
    .with_token(system_token)
    .business_verification()
    .submit(&our_business, &merchant_business, &[document])
    .await?;
// receipt.verification_attempts: 1, 2 or 3 of the merchant's three.
```

- **Three submissions per merchant**; after three rejections the merchant
  verifies on their own. `submit` is never retried: after a lost answer,
  list the merchant's submissions before submitting again.
- **Documents** are checked before anything is sent: one to three, PDF,
  JPEG/JPG or PNG (by extension with `VerificationDocument::from_file_name`,
  or a `DocumentType`), at most 5 MB each, and content that is the type
  it claims. Which documents Meta accepts as proof is its Help Center's
  call ("Upload official documents to verify your business").
- **The decision arrives by webhook**, in about five minutes (sometimes
  hours): `account_update` with `PARTNER_CLIENT_CERTIFICATION_STATUS_UPDATE`,
  read as `AccountUpdateValue::partner_client_certification_info`
  (`client_business_id`, a `CertificationStatus`, `rejection_reasons`).
  Your app must be subscribed to `account_update` and to the merchant's
  WABA. `RejectionReason::parse` reads a reason in either of Meta's
  spellings; `BUSINESS NOT ELIGIBLE` means the merchant can only verify
  themselves. Meta asks for a Direct Support ticket when no webhook has
  come after 24 hours.
- Not settled by Meta's pages (the code's choice in brackets): the values
  of a submission's `verification_status` [the five `account_update`
  documents for the same submission's `status`, any other kept as
  `SubmissionStatus::Other`]; the format of `submitted_time` and
  `update_time` [kept as Meta's strings]; how the submissions list filters
  by merchant [`end_business_id` as a parameter, as the edge's reference
  says, not inside `fields` as the page's example writes it].

The skill's
[`business_verification.rs`](../../../skills/meta-whatsapp-rs-embedded-signup/examples/business_verification.rs)
does all three: look, then submit; read the webhook; check the status.
