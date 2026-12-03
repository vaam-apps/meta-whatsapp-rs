# How credentials stay with Meta

Part of [meta-whatsapp-rs architecture](architecture.md).

### Credentials never leave Meta

`GraphRequest` attaches a token to the configured Graph endpoint (same
scheme, host and port; `https://graph.facebook.com` unless
`ClientBuilder::endpoint` names a proxy, in which case production Graph is
just another host) and to what its credential rules allow. The rules are
data (`CREDENTIAL_RULES`, next to `GraphRequest`), one line per documented
need; every line is `https` on the default port and an exact host, and
adds a method and a path rule:

| Rule | Why |
| --- | --- |
| `https://lookaside.fbsbx.com`, any method, any path | media download URLs point there, and Meta refuses a download without the token |
| `GET https://api.facebook.com/{digits}/parent-bsuid-accounts`, nothing else on that host | the Parent BSUID Accounts API (`Business::parent_bsuid_account`) is served there, not on Graph, and takes no API version (`business-scoped-user-ids`, § Get parent BSUID account; the page's changelog entry of May 28, 2026 corrected its host from `graph.facebook.com`) |

The second line's path is matched as it goes on the wire, after URL
parsing (percent-encoding kept, so `%2F` is not a separator and `%31` not
a digit; `.` and `..` resolved): exactly two segments, the first ASCII
digits, the second the literal edge, and no query, fragment or user info.
A version segment, a trailing segment or slash, another method, `http`,
another port, or any other path on `api.facebook.com` is refused. Neither
rule follows the configured endpoint: behind a proxy the token goes to the
proxy and to these two, never to `graph.facebook.com` (an egress proxy
that must see every request belongs in the `HttpTransport`). A new line
widens where credentials go, so it goes through the security review.

Any other URL with a token (another Meta host such as `*.whatsapp.net` or
`*.fbcdn.net`, a subdomain, a look-alike — the host is compared exactly
after URL parsing, so suffixes, trailing dots and IDN homographs do not
match —, another port, plain HTTP) fails with `ValidationError` on `url`
before the transport sees it; the error names the host, the method and the
rules, never the path, the query or the token. Inside the library, the
only requests to an absolute URL are `Media::download_with_info` and
`Business::parent_bsuid_account`; integrators reach the same check through
`Client::request_url`, and cannot step around it with a header:
`GraphRequest::header` refuses `Authorization`, `Proxy-Authorization` and
`Cookie` (any case, with or without `no_auth()`; a validation error on the
name before any request), and a URL with a user name or password is
refused on send (reqwest would send them as `Authorization: Basic`, to
any host), so `bearer()` and `oauth()`, which the check covers, are the
only ways to attach an `Authorization` header. A secret an integrator puts
in a query parameter or in another header goes where that URL goes: the
check does not read them. Pagination re-issues the original request
with `after=` rather than following `paging.next`.

The check covers the URL the client hands to the transport, so a redirect
must not carry the token further: that is the `HttpTransport` port's rule
(its rustdoc). reqwest rebuilds every hop from the request's original
headers and drops the credentials only on a hop that changes scheme, host
or port from the URL that answered it, so it would send the token to
another path on `api.facebook.com`, past the second rule, and, after a hop
to another origin, to any URL within that origin. The stock
`ReqwestTransport` therefore sends a request that carries a credential
(a credential header, or user info in its URL, which reqwest turns into
one) through a client that follows no hop keeping scheme, host and port
(the 3xx is the response, an `Error::Http` in the client), and follows a
hop to another origin without it, up to 10. That policy is public,
`meta_whatsapp_adapters::http::credential_redirect_policy()`. A request
without credentials follows reqwest's default. Integrators who build
their own `reqwest::Client`s pass two to `ReqwestTransport::with_clients`,
the credentialed one built with that policy (or with no redirects). The
single client given to `ReqwestTransport::with_client` sends every
request, so its policy is the credentialed requests' too: the transport
cannot change a built client's policy, nor stop reqwest following a
redirect inside `execute`, so that client must be built with the policy
or with no redirects (its rustdoc says so, and points to `with_clients`).

**Decided 2026-09-27 (coordinator, owner's delegation)**, on the choices
roadmap L10a's draft proposed:

- The rules do not follow a configured Graph endpoint or proxy: behind
  one, the token goes to the proxy, the media host and the one Parent
  BSUID Accounts URL. A Graph proxy stands in for Graph, which serves
  neither. Swappable by setting the proxy on the transport
  (`HTTPS_PROXY`, or proxied clients in `ReqwestTransport::with_clients`,
  or another `HttpTransport`), which then sees every request. Roadmap
  L10a.
- The business id in the rule and in `Business::parent_bsuid_account`
  is ASCII digits: fail closed, since Meta documents no other shape and
  every id its pages show is digits. Swappable only by a reviewed change
  to the rule's line. Roadmap L10a.
- An exact rule allows no query, fragment or user info: the one URL it
  exists for has none. Swappable only by a reviewed change to
  `PathRule::Exact`. Roadmap L10a.
- `ParentBsuidAccount::parent_bsuid_account_id` is a `String`: core has
  no id type for it. Swappable by a typed id in core, a change of the
  field's type. Roadmap L10a.
- `parent_bsuid_account_id` is required and `enrolled_business_portfolios`
  defaults to empty: what Meta answers for a portfolio that is not
  enrolled is not documented, so an answer without the id is a decode
  error rather than a guess. Swappable by reading the same URL as JSON
  (`client.request_url(Method::GET, url).send::<serde_json::Value>()`,
  which the rule allows). Roadmap L10a.
- The media host's rule is unchanged (any method, any path; pinned by
  `the_media_rule_is_unchanged`): narrowing it to `GET` is a separate
  change. No code.
