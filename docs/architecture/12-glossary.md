# Glossary

| Term | Meaning |
| --- | --- |
| WABA | A WhatsApp Business Account on Meta's side. It holds the business phone numbers. |
| Phone number id | Meta's id of one business number. `messages(…)` takes it, not the phone number. |
| BSUID | A business-scoped user id (`user_id`). Key a customer by it: since 2026 the phone number (`wa_id`) may be absent. |
| Customer service window | The 24 hours after a customer's message. Free-form replies go inside it; templates outside it. |
| Embedded Signup | Meta's flow in which a merchant connects their own number to your app. |
| Tech Provider | An Embedded Signup mode in which each merchant adds a payment method and pays Meta. |
| Solution Partner | An Embedded Signup mode in which your credit line pays Meta for every merchant you onboard. |
| Coexistence | A merchant keeps using the WhatsApp Business app on a number that your app also serves. |
| Port | A trait in `meta-whatsapp-core` that an adapter implements, such as `KvStore` or `HttpTransport`. |
| Adapter | An implementation of a port: reqwest, a memory, Postgres, SQLite, Redis or MongoDB store, a sink. |
| Facade | The `meta-whatsapp-rs` crate that integrators depend on. |
| Stable identifier | A name that stored data depends on, so it never changes. |
| Tenant | In the service, one of your merchants, or your own store. It owns WABAs and has its own API keys. |

Sources: [guides/getting-started.md](../guides/getting-started.md),
[guides/webhooks.md § 5](../guides/webhooks.md#5-which-events-matter),
[guides/embedded-signup.md](../guides/embedded-signup.md),
[guides/embedded-signup/coexistence.md](../guides/embedded-signup/coexistence.md),
[architecture.md](../architecture.md),
[stable-identifiers.md](../stable-identifiers.md#stable-identifiers),
[guides/server/tenants-and-keys.md](../guides/server/tenants-and-keys.md), [service.md](../service.md).
