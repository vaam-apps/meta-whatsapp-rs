# Partner modes, payments and coexistence in the client

Part of [meta-whatsapp-rs architecture](architecture.md).

**Tech Provider or Solution Partner, per deployment** (owner's decision,
2026-09-24). Without `EmbeddedSignup::solution_partner(SolutionPartner)`,
onboarding is the Tech Provider flow above, request for request. With it
(`SolutionPartner { system_token (private), system_user_id, credit_line_id,
method, default_currency, system_user_tasks }`), following Meta's Solution
Partner order (subscribe → share the credit line → register). The partner
is liable to Meta for every message on a shared line and an attached line
cannot be taken back, so the design is fail-closed:

- The WABA currency (`WabaCurrency`: AUD EUR GBP IDR INR USD, `Other`
  only on purpose) comes from `OnboardingRequest::currency`, else the
  default; missing, it is a `ValidationError` before the code is
  exchanged. A Tech Provider request naming one (or a re-share) is refused
  the same way. The first currency is sealed before the first share is
  posted; another one is refused later.
- **Approval required before sharing** (the owner confirmed it on
  2026-09-25): plain `onboard` is refused
  (`CreditError::ApprovalRequired`, before the code is exchanged); tenant
  checks on the verified ids go in `onboard_with_approval`, which runs
  before `store_token` and records the approval in the credit ledger
  (`approved_at`), bound to the token record it stores
  (`approved_token_created_at`). `resume` shares only for a WABA whose
  stored token record was approved so; `resume_with_approval` approves a
  token stored without one (Tech Provider mode before a switch, or stored
  again since). The policy stays the integrator's (`OPEN_QUESTIONS.md`
  #6).
- `CreditSharing::ShareAndAttach` (default, Meta's current method):
  `assign_system_user` (`POST /{waba}/assigned_users`, system user token,
  the method's documented prerequisite), then
  `whatsapp_credit_sharing_and_attach` (system user token).
  `CreditSharing::ShareThenAttach` (Meta's alternate method):
  `whatsapp_credit_sharing` with the **verified** owner business (system
  user token), then `whatsapp_credit_attach` with the merchant's business
  token.
- `share_credit_line` holds a per-WABA lease (`put_if_absent` with a
  300 s expiry, renewed by compare-and-swap right before each POST; lost,
  the step posts nothing more; the request timeout must stay well below
  it, and a post that outlives it anyway, whose answer is lost or not
  recorded, sets the pending-share flag again whatever cleared it
  meanwhile) and checks before it posts, in `onboard` and
  `resume` alike: the line's records for the owner business
  (`owning_credit_allocation_configs`, only records naming that business)
  plus the recorded allocation, each with its `request_status` (the lookup
  does not say whether a record was revoked; no status is active, an
  undocumented one is `StatusUnknown`); an active one whose receiving
  credential is the WABA's `primary_funding_id` means nothing is posted. A
  POST whose answer is lost (a timeout, a 5xx) may have succeeded and Meta
  refuses a second attach, so it is `Reconcile` (not retryable), and a
  share is never posted again without that check: the ledger seals
  `pending_share` before each POST and clears it once the allocation is
  recorded (merged by compare-and-swap, never reported busy after a POST)
  or Meta provably did nothing, and a pending share nothing explains on a
  funded WABA is `Reconcile`. When nothing funds the WABA the share is
  posted again, which assumes Meta's lookup and `primary_funding_id` show
  an applied share at once (undocumented). A refused attach after the
  two-call method's share is `AttachFailed` and keeps the flag.
  No owner business, no share (`OwnerUnknown`). A business marked
  revoked, or with only `DELETED` records, is refused unless
  `OnboardingRequest::reshare_after_revocation` opts in.
- **A revocation racing a share**: the revocation writes its marker
  before it looks anything up; the share reads the marker after its POST,
  whatever the POST's outcome (a lost answer included). One of them sees
  the other: a share that finds a new or changed marker revokes by
  business what it may have made (the allocation it got back or
  recorded; with a lost answer, every active record naming the business,
  of which only one revoked now can be that share): `Revoked` with
  `posted` once that is revoked (the flag settled), else `Reconcile` with
  the share kept pending. The revocation, meanwhile, re-reads the ledger
  after marking: a pending share of which it revoked nothing makes it
  `RevocationIncomplete` with `share_pending` (retryable), never `Ok`, and
  one it revoked a record for is settled. A marker plus a pending share
  makes a later onboarding `Reconcile`, not `Revoked`. An opted-in
  re-share clears the marker only by compare-and-swap on the version it
  read; a marker another opted-in re-share deleted counts as none (its
  opt-in funds the business again anyway), so a revocation between that
  re-share's read and its clear, whose lookup missed a third share, goes
  unseen by that third share.
- **A pending share Meta never lists** (a post that never reached it)
  would keep every revocation incomplete for good, so an operator clears
  it (the owner's decision, 2026-09-25):
  `clear_pending_share(&waba_id, cleared_by, acknowledged_funding,
  &vault)`, after checking Meta Business Suite. It posts nothing and
  holds the WABA's credit lease (renewed before any ledger write; the
  clear is compare-and-swapped on the version it read). It checks Meta
  first, as a share does: the line's records for the owner business and
  the recorded allocation, with their `request_status`, and the WABA's
  `primary_funding_id` (merchant token). An active record, one of
  undocumented status, or one the lookup returned naming no business
  clears nothing (`PendingShareClearance::NotCleared`; a record funding
  the WABA is recorded as its allocation). Nor does a
  `primary_funding_id` that no record explains, unless
  `acknowledged_funding` is exactly that id: it may be the lost share
  itself, applied before Meta's lookup lists it (the state a share calls
  `Reconcile`), and only a person looking at Meta Business Suite can
  tell it from the merchant's own card. Otherwise the flag is cleared and
  a `ClearedShare` (who, when, the pending share's time, the acknowledged
  funding) is appended to the record's audit trail. Revocation and
  `offboard` then behave as if nothing had been posted. The library
  imposes no minimum age on the pending share (Meta documents no delay;
  the owner rejected an automatic settle time): the operator waits.
- **The credit ledger** (`TokenVault::credit`, `revoked_business`):
  `credit/<WABA>` holds the owner, the allocation, the currency, the
  approval, the pending-share flag and the operator clearances
  (`cleared_shares`), written by compare-and-swap, with fields a later
  revision adds (to the record or to an audit entry) kept as read so a
  rollback does not drop them (a revision older than the trail drops
  the trail itself; integrators keep their own append-only log);
  `revoked/<BUSINESS>` marks a revoked business; both sealed with the
  vault keys (AAD bound to the store key), re-sealed on read like tokens,
  and left by `TokenVault::delete`, so revocation works after the token
  is gone (`rotate` covers them, `rotate_business` a marker no credit
  record names). Sealing stops forgery and moving; it does not stop
  someone with write access to the store from deleting a record or
  putting back an older copy (rollback is out of scope). The token record
  keeps its pre-Solution-Partner format.
- `revoke_credit_line(&waba_id, owner_business_id, &vault)` resolves the
  business (recorded at onboarding, else named by Meta's record of the
  recorded allocation and written back, else a signed webhook's
  `owner_business_id` if the line has records naming it; a contradicting
  one revokes nothing; one whose check failed is marked once the
  revocation's own lookup finds records naming it), marks it revoked
  (replacing an unreadable marker; a failed marker write does not stop
  the `DELETE`s), then revokes every active record naming it plus the
  recorded allocation, confirming each; every record is attempted, and
  what is left undone is `RevocationIncomplete` with the report.
  `revoke_business_credit_line` does the same from a business id alone.
  Nothing calls either for the integrator: the owner's decision
  (2026-09-25) is that its `account_update` handler revokes at once on
  every `PARTNER_REMOVED` of its solution, coexistence ones with
  `disconnection_info` included; a merchant who reconnects onboards again
  with `reshare_after_revocation`.
  `offboard` revokes first and deletes the token second; with nothing to
  address and no share in the ledger it just deletes, a recorded share
  revocation cannot find is `Reconcile` with the token kept, and a
  pending share it revoked nothing for is `RevocationIncomplete` with the
  token kept. `offboard_if_unchanged` revokes the same way, then deletes
  only the token at the version the caller read (`delete_if_unchanged`):
  for a caller whose records may move the WABA to another holder during
  the revocation's calls (the service). A recorded business is marked revoked even when nothing
  was ever shared with it (the owner's decision, 2026-09-25): the marker
  precedes any lookup, which is what stops a racing share from
  surviving, and funding that business later takes
  `reshare_after_revocation`.

The calls themselves are `meta_whatsapp_client::credit_lines` (list, share-and-attach,
share, attach, receiving credential, primary funding, find records,
revoke, status, and `is_shared`): each authenticates with its client's
token, the partner's system user token except for `attach` and
`primary_funding` (the merchant's business token).

Partner-led business verification is `meta_whatsapp_client::business_verification`
(submit a merchant's business with its documents, list submissions,
business verification status), outside onboarding: submitting and listing
take the partner's system user token, the status the merchant's business
token. Documents are checked before the request (count, type, size,
content matching the type), and a submission is never replayed (Meta
allows three per merchant). The decision is the `account_update` webhook
`PARTNER_CLIENT_CERTIFICATION_STATUS_UPDATE`.

Multi-Partner Solutions and migration intents are `meta_whatsapp_client::partners`
(`solutions`: create, accept, reject, the three deactivation calls, a
solution and its partners, an app's solutions and connected client
businesses, and a client's business token through a solution;
`migration`: `set_solution_migration_intent` and reading an intent),
also outside onboarding and each on its client's token. The business
token a solution gives is an `AccessToken`, decoded so that a body that
fails to parse reaches no error; no call there is replayed after a
timeout but the reads.

Payments (India and Brazil, roadmap P1a to P1d) are
`meta_whatsapp_client::payments`: the `order_details` and `order_status`
messages are `Interactive` variants of `messages` (re-exported there),
checked against every rule the pages state for their currency (`INR`
India's, `BRL` Brazil's), with amounts as `{value, offset}`; the payment
templates' order details and payment request buttons and order status
component are `templates` parts, checked by the same rules, and a
payment object the client does not type is refused, never sent
unchecked. The payment webhooks (India's status of type `payment`,
Brazil's `payment_method` reply) are typed in
`meta_whatsapp_webhooks::fields::payments`, and never fail their change.
The payment lookup
and refunds hang off the phone number (`Client::payments`), the payment
configurations off the WABA (`Client::payment_configurations`). A refund,
a configuration's creation and an OAuth link are never replayed after a
timeout; the OAuth link is a `SecretUrl`. No call accepts the WhatsApp
Payments terms of service. India's checkout button templates (P1d) add
the checkout endpoint, `payments::checkout` behind `flows-endpoint`: it
reuses the Flows endpoint's key and crypto (`FlowEndpointKey`, one
generic decryption inside the crate), never a copy, and checks an
answer before it is sealed. A third party validation's encrypted bank
details are a secret newtype, out of `Debug`.

`EsVersion`'s v2, v3 and their public previews are `#[deprecated]`: Meta
deprecates them on 2026-10-15.

Coexistence: `smb_app_data` sync (contacts, history) within 24h.
