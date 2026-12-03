# Open questions

Decisions the implementation did **not** make when it was written. Each
entry says what the code does today, so nothing here is a hidden default.

**From 2026-09-26 the owner delegates these decisions**, under the rule
in [AGENTS.md § Decisions](AGENTS.md#decisions) (and
[design §10](https://github.com/vaam-apps/meta-whatsapp-rs/blob/74a41ab/docs/design/server.md#10-decisions) for the service): an
entry is decided when its choice ships swappable, or names the roadmap
item that adds the swap. Legal and terms-of-service choices, and what
cannot be undone (irreversible deletion or data migrations, released
contracts, stable identifiers), stay the owner's, even when swappable.
A legal act Meta ties to an API call is exposed as an explicit, audited
operator action and never taken automatically; performing it is the
deployer's decision.

**Recording format.** A decided entry keeps its text and gains one
paragraph: `**Decided <date> (<who>, owner's delegation):** <the
choice>. <why>. Swappable by <how>. Roadmap <item>.`, or `No code.` in
place of the roadmap item. An entry left for the owner gains
`**Left open on <date>:** <why it is the owner's>.` Design §10's rows
carry the same parts.

**Deleting an entry.** A decided entry stays here, marked, until its
roadmap item lands (at once for `No code.`), the CHANGELOG lists it
under "Open questions decided", and nothing cites it (guides, skills,
the design, the code); then it is deleted. A section heading stays when
its last entry goes, with a line saying so: guides and skills link to
its anchor.

On 2026-11-01, 25 entries are decided and 2 stay open: #33 and #46
(each a data migration).

Numbers are permanent (the code, docs and skills cite them) and not in
order within a section. Markdown renders a list with its first item's
number and counts up from there, so an entry out of sequence starts a list
of its own, after an HTML comment; keep that when you add one.

## The questions, by section

- [Naming and publishing](docs/open-questions/naming-and-publishing.md): #2
- [Embedded Signup (onboarding merchants)](docs/open-questions/embedded-signup-onboarding-merchants.md): #4, #5, #6, #7, #8, #9, #11, #12
- [Authentication (OTP)](docs/open-questions/authentication-otp.md): #13, #14
- [Webhooks](docs/open-questions/webhooks.md): #15
- [Storage](docs/open-questions/storage.md): #19
- [Security posture](docs/open-questions/security-posture.md): #21
- [Product details](docs/open-questions/product-details.md): #23, #24, #25, #26, #45
- [API conventions](docs/open-questions/api-conventions.md): #28, #29
- [Webhooks and live updates](docs/open-questions/webhooks-and-live-updates.md): #30
- [CMS inbox](docs/open-questions/cms-inbox.md): #32, #33, #44
- [Service (meta-whatsapp-server)](docs/open-questions/service-meta-whatsapp-server.md): #43, #46
