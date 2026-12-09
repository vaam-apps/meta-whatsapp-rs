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
- [Rows 38 to 49](stable-identifiers/rows-38-49.md), from `wa_server_signup_attempts`
- [Rows 50 to 54](stable-identifiers/rows-50-53.md), from `wa.bot.jobs`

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

