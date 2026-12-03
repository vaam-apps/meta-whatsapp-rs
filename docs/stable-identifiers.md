# The stable identifiers

Part of [meta-whatsapp-rs architecture](architecture.md).

## Stable identifiers

These never change, whatever the project is called: each is encrypted
into, hashed into, or names data already stored (or, for a lock, is what
replicas of two releases must agree on while a deploy rolls), so changing
one strands that data (or makes `migrate` refuse the database) on the
next upgrade. The library's predate the rename from wa-rs to
meta-whatsapp-rs and keep the old name; the service's
(`meta-whatsapp-server`) postdate it and carry the new one, and are just
as fixed. A test pins each one's exact bytes; a change that fails it is a
data migration, not a rename. The pins spell the `w` of their literals
`\x77`, or pin opaque bytes (captured records, digests, known answers
computed apart from the code), so that a search-and-replace cannot
rewrite them along with the code.

The table has one row per identifier. It is split into parts:

- [Rows 1 to 26](stable-identifiers/rows-1-26.md), from `wa-rs/token-vault/v1`
- [Rows 27 to 37](stable-identifiers/rows-27-37.md), from `meta-whatsapp-server/outbox-key/v1`
- [Rows 38 to 49](stable-identifiers/rows-38-49.md), from `wa_server_signup_attempts` (`waba_id`, its primary key, referencing `wa_server_wabas` `ON DELETE CASCADE`; `tenant_id`; `failed_step`, one of the library's step names; `session`, the library's `SessionInfo` as JSON; `finish_kind`, a `FinishKind`'s event string; `created_at`, `updated_at`), `wa_server_vault_records` (`kind`, `waba` or `business`; `id`; `recorded_at`; primary key `(kind, id)`), migration 6 (`signup`) (added by roadmap M3a; every name **pending the owner's confirmation before the first release**, roadmap § Owner touchpoints)
- [Rows 50 to 53](stable-identifiers/rows-50-53.md), from `wa.bot.jobs`, `wa.bot.jobs.due`, `wa.bot.jobs.sent`, `wa.bot.jobs.message`, `wa.bot.jobs.limited` (**pending the owner's confirmation before the first release**, roadmap § Owner touchpoints; added by B3)

Library store namespaces are `wa.<module>[.<purpose>]` (`wa.token`,
`wa.otp.rate`, `wa.webhook.dedup`, `wa.bot.cooldown`): a new typed store
takes one under its module, and an integrator who keeps their own
records in the same `KvStore` stays clear of `wa.`. A row marked pending
was added after the table was last confirmed: the owner confirms it
before the first release, and until then it may still change without a
data migration.

Not ours to rename either: Meta's names (`wa_id`, `wamid`, `waba_id`,
`wa.me`, `WA_EMBEDDED_SIGNUP`, …), and the `WA_` environment variables
of the examples and the dev container (`WA_TENANTS`, `WA_OTP_NAMESPACE`,
`WA_FIREWALL_*`, …), which are about WhatsApp, not about this project.
