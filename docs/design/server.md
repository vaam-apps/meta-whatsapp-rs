# Design: the service

The design of `meta-whatsapp-server` left this repository on 2026-12-03,
by the owner's decision of that day. The repository keeps short pages on
how each part works. Read the full design, with its decisions (D1 onwards)
and its delivery plan, as it was at commit `74a41ab`:
[docs/design/server.md at 74a41ab](https://github.com/vaam-apps/meta-whatsapp-rs/blob/74a41ab/docs/design/server.md).
The code's comments still cite its sections ("design §4.4").

What the code and the tests read from it stays here:

- [The error model](../guides/server/error-model.md): section 5, word for
  word. The service's tests read its table of codes.
- [docs/data/design.toml](https://github.com/vaam-apps/meta-whatsapp-rs/blob/main/docs/data/design.toml): the decision ids and the
  library batches L1 to L6, which the docs cite.

How the service works today: [Service](../service.md) and
[Run the service](../guides/server.md).
