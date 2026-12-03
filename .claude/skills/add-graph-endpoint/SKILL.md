---
name: add-graph-endpoint
description: "Recipe for adding or changing a Graph API endpoint wrapper in meta-whatsapp-client — typed request/response, local validation, secrets, pagination with cursors, ScriptedTransport tests. Use when wrapping a new WhatsApp Cloud API or Business Management API endpoint or fixing an existing one."
metadata:
  internal: true
---

# Adding a Graph endpoint

1. **Read the page** (`meta-docs` skill). Note method, path, required
   permission, every request field with its limits, the response example,
   and endpoint-specific error codes.
2. **Pick the module** by the object the path hangs off: `/{PHONE_NUMBER_ID}/…`
   → a phone-number-scoped module (`messages`, `media`, `phone_numbers`, …),
   `/{WABA_ID}/…` → `waba`, `templates`, `flows`, `analytics`, `signups`;
   Solution Partner credit lines (`/{CREDIT_LINE_ID}/…`,
   `/{ALLOCATION_CONFIG_ID}`) → `credit_lines`; partner-led business
   verification (`/{BUSINESS_ID}/self_certify_whatsapp_business`,
   `…/self_certified_whatsapp_business_submissions`, a business's
   `verification_status`) → `business_verification`. When one family mixes
   tokens (the partner's system user token for most credit line calls, the
   merchant's business token for `attach` and `primary_funding`), take the
   token from the `Client` the caller built and say which one in the
   module docs and each method's rustdoc; never store a second token in
   the API struct.
3. **Types**: request struct `#[derive(Serialize)]` with
   `#[serde(skip_serializing_if = "Option::is_none")]` on optionals;
   response `#[derive(Deserialize)]`, no `deny_unknown_fields`. Ids use
   `meta_whatsapp_core::ids` newtypes. Secrets the caller supplies (PINs, codes) are
   newtypes that validate on construction and redact `Debug`
   (`phone_numbers::TwoStepPin`, `embedded_signup::SignupCode`); take them
   by reference and call `expose_secret()` only to fill the request body.
   A response link that is its own credential (a token in its query, a
   signed CDN link) is a `common::SecretUrl` (re-export it from the
   family's module), never a `String`: the derived `Debug` would print it.
   - **Enums Meta may extend** are written with
     `meta_whatsapp_core::open_enum!` (`use meta_whatsapp_core::open_enum;`,
     `Variant => "WIRE" | "ALIAS"`, options `#![case_insensitive]`,
     `#![normalize = fn]`, `#![string_only]`; its module docs say when
     each applies): any value the docs do not list lands in
     `Other(String)`, verbatim, and serializes back unchanged
     (roadmap L20a). Never hand-write one, and
     **never a unit `#[serde(other)] Unknown`**: it drops Meta's value and
     writes its own name back. A documented `UNKNOWN` is an ordinary
     variant; a documented `OTHER` is named after what it is
     (`FlowCategory::OtherCategory`). Add the new enum to the list in
     `crates/meta-whatsapp-rs/tests/open_enums.rs`, which fails until you
     do.
4. **Method** on the module's API struct. Paths containing an id are built
   **only** with the segment API `self.client.get_at/post_at/delete_at(&[..])`
   — never `client.post(&format!("{}/…", id))`: `GraphEndpoint::url` splits
   on `/`, so an id like `123/subscribed_apps` would address another object
   with the tenant's token. `client.get/post/delete("literal/path")` is for
   literal paths only (e.g. `"oauth/access_token"`).

   The real `phone_numbers::PhoneNumber::register`:

   ```rust
   pub async fn register(
       &self,
       pin: &TwoStepPin, // validated when built: exactly 6 digits
       data_localization_region: Option<&DataLocalizationRegion>,
   ) -> Result<()> {
       if let Some(region) = data_localization_region {
           region.validate()?; // ValidationError naming the field
       }
       self.client
           .post_at(&[self.phone_number_id.as_str(), "register"])
           .json(&RegisterBody {
               messaging_product: "whatsapp",
               pin: pin.expose_secret(),
               data_localization_region,
           })
           .context("register response")
           .send_success()
           .await
   }
   ```

   - `{"success": true}` responses → `send_success()`.
   - Mark a POST `.idempotent(true)` only if replaying cannot duplicate an
     effect (`register` is not: Meta counts 10 registrations per 72 h).
5. **Lists** return one page, `Page<T>`, and take the cursor in a query
   struct, next to the endpoint's filters and `limit`:

   ```rust
   #[derive(Debug, Clone, Default, PartialEq, Eq)]
   pub struct ListQrCodes {
       pub limit: Option<u32>,
       /// Cursor from a previous page's `paging.cursors.after`.
       pub after: Option<String>,
       /// Cursor from a previous page's `paging.cursors.before`.
       pub before: Option<String>,
       // … the endpoint's own filters
   }

   pub async fn list(&self, query: &ListQrCodes) -> Result<Page<QrCode>> {
       self.list_request(query)?
           .query_opt("after", query.after.as_deref())
           .query_opt("before", query.before.as_deref())
           .send()
           .await
   }
   ```

   The caller pages on with `page.next_cursor()` (`Some` only when Meta
   sent a `next` link) as the next query's `after`. Add `…_stream(&query)`
   returning `request.paginate::<T>()`: it manages the cursors itself
   (re-issuing the request with `after=`, never following `paging.next`),
   so it refuses a query that already has `after`/`before` with a
   `ValidationError`, yielded as the stream's single item: call
   `crate::request::reject_cursors` first. Reference: `qr_codes`
   (`ListQrCodes`, `list`, `list_stream`) and `block_users`. Every list
   follows this since the conventions follow-up (`ListSignups`,
   `ListAssignedUsers`, `ListFlows`, `ListFlowAssets`, `ListClientWabas`,
   the analytics queries…), except `waba.subscribed_apps` and
   `templates.library`,
   whose pages document no pagination: add a cursor only where the docs
   show `after`/`before` or a `paging.cursors` object, and say so in the
   method's rustdoc when there is none. Name a new query `List<Things>`
   (`docs/architecture.md`, rule 10); the older `*Query` names
   (`PhoneNumbersQuery`, `WabaListQuery`, `TemplateListQuery`,
   `LibraryQuery`, and the three paged analytics queries,
   `TemplateAnalyticsQuery`, `TemplateGroupAnalyticsQuery` and
   `GroupAnalyticsQuery`) are known exceptions that stay. A page that
   fails to decode is withheld by `decode_json` on its own (its links can
   carry the token); decode a `send_raw()` page with `decode_json`, never
   `Error::decode` on the body (`error-tree` skill), and add the new list
   to the enumeration in `request::paging_withheld_tests`. Follow the module's struct style (builders on
   `#[non_exhaustive]` queries, pub fields elsewhere); a stream always
   takes the query, even when it has nothing but cursors.
6. **Tests** (in the module, `#[cfg(test)]`), with the docs' examples:

   ```rust
   let t = ScriptedTransport::new();
   t.push_json(200, json!({"success": true}));
   let client = Client::builder().transport(t.clone()).access_token("T").build().unwrap();
   let pin = TwoStepPin::new("212834").unwrap();
   client.phone_number("106540352242922").register(&pin, None).await.unwrap();
   let req = t.last_request().unwrap();
   assert_eq!(req.method, Method::POST);
   assert_eq!(req.path(), "/v25.0/106540352242922/register");
   assert_eq!(req.json(), Some(json!({"messaging_product": "whatsapp", "pin": "212834"})));
   assert_eq!(t.remaining(), 0);
   ```

   Cover: the happy path with the docs' example response, one Graph error
   mapped to the right `ErrorKind`, every local validation, that an id
   containing `/` stays one segment (`/v25.0/123%2Fx/register`), and for a
   list: the cursor reaches the query (`req.query("after")`), and the
   stream follows two pages and refuses a caller's cursor.
7. **Docs**: rustdoc on every public item; module doc lists the Meta
   paths. In the same PR, update `docs/coverage.md` and the capability's
   row in `docs/parity.md` (the symbol that now does it, and its status).
   Update its category in `docs/categories.md` when that moves. Set the
   item's `done = true` in `docs/data/roadmap.toml` and drop it from
   `docs/roadmap.md`. `just test` runs `tests/docs_tables.rs` over them.
8. `just ci`.
