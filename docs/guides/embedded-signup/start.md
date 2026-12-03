# Embedded Signup: set up and start

Part of [Embedded Signup: merchants connect their own number](../embedded-signup.md).

## 1. On Meta's side

| # | Step | Meta's page |
| --- | --- | --- |
| 1 | Become a Tech Provider: verify your business, then pass App Review for **Advanced access** to `whatsapp_business_messaging` and `whatsapp_business_management`. Without it, merchants cannot grant your app those permissions in the popup, and calls on their WABAs fail with Graph error `200`. | [get-started-for-tech-providers](https://developers.facebook.com/documentation/business-messaging/whatsapp/solution-providers/get-started-for-tech-providers), [permissions](https://developers.facebook.com/documentation/business-messaging/whatsapp/permissions) |
| 2 | Facebook Login for Business → Settings → Client OAuth settings: switch on client OAuth login, web OAuth login, enforce HTTPS, embedded browser OAuth login, strict mode for redirect URIs and login with the JavaScript SDK. List every domain that serves the connect page (development ones too, HTTPS only) under **Allowed domains** and **Valid OAuth redirect URIs**; otherwise the popup never hands the code back. | [embedded-signup/implementation](https://developers.facebook.com/documentation/business-messaging/whatsapp/embedded-signup/implementation) |
| 3 | Facebook Login for Business → Configurations: create a configuration from Meta's WhatsApp Embedded Signup template (or a custom one using the WhatsApp Embedded Signup login variation). Ask only for the assets you use: every extra screen loses merchants. Keep the **configuration id**. | same |
| 4 | Configure your app's webhook callback ([webhooks.md](../webhooks.md)) and subscribe to `messages` and `account_update` (Meta requires the latter for Embedded Signup). | [webhooks/overview](https://developers.facebook.com/documentation/business-messaging/whatsapp/webhooks/overview) |
| 5 | Tech Provider: tell each merchant to add a payment method in WhatsApp Manager after connecting; until then their number cannot send. A Solution Partner shares its credit line instead ([below](solution-partner.md#solution-partner-mode)). | [onboarding-customers-as-a-tech-provider](https://developers.facebook.com/documentation/business-messaging/whatsapp/embedded-signup/onboarding-customers-as-a-tech-provider) |

The page needs only the **app id** and the **configuration id**; the **app
secret** stays on the server.

## 2. Wire the backend once

```rust
use std::sync::Arc;
use meta_whatsapp_rs::adapters::store::PostgresKvStore;
use meta_whatsapp_rs::client::embedded_signup::{SignupSessions, TokenVault, VaultKey, VaultKeys};
use meta_whatsapp_rs::core::ids::AppId;
use meta_whatsapp_rs::prelude::*;

let kv: Arc<dyn KvStore> = Arc::new(PostgresKvStore::new(pool.clone())); // shared by every instance
let client = meta_whatsapp_rs::client_builder()?.build()?; // no default token: onboarding acts as the app, then as the merchant
let es = client.embedded_signup(AppCredentials::new(AppId::new(app_id)?, app_secret)); // digits only
let vault = TokenVault::new(kv.clone(), VaultKeys::new(VaultKey::from_base64("2026-09", &vault_key_b64)?))?;
let sessions = SignupSessions::new(kv);
```

Use a shared, persistent `KvStore` (Postgres, or Redis with persistence and
the `noeviction` policy): the callback may land on another instance than the
start, and the vault holds every merchant's token. `MemoryKvStore` loses
them all on restart.

## 3. Start an attempt

Behind your own authentication, bind a single-use state to the merchant and
hand the page the `FB.login` options:

```rust
use std::time::Duration;
use meta_whatsapp_rs::client::embedded_signup::LaunchOptions;

let state = sessions.start(&merchant_id, Duration::from_mins(15)).await?; // minutes: several screens, maybe an SMS
let options = LaunchOptions::new(config_id.as_str()).to_json()?; // .coexistence() for WhatsApp Business app users
// respond {"state": state.as_str(), "options": options}
```

## 4. The page

The page is served to a merchant signed in to your CMS: both `fetch` calls
carry their session (a cookie here), and the backend takes the merchant
from it, never from anything the page sends. The page also asks for the
number's two-step verification PIN (section 5).

```html
<script async defer crossorigin="anonymous" src="https://connect.facebook.net/en_US/sdk.js"></script>
<script>
  window.fbAsyncInit = () => FB.init({ appId: '<APP_ID>', autoLogAppEvents: true, xfbml: true, version: 'v25.0' });

  let attempt = null, code = null, sessionEvent = null, sent = false;
  // Fetched before the click: FB.login must run inside the click handler or the popup is blocked.
  fetch('/whatsapp/connect', { method: 'POST' }).then((r) => r.json())
    .then((a) => { attempt = a; document.getElementById('connect').disabled = false; });

  window.addEventListener('message', (e) => {
    let url;
    try { url = new URL(e.origin); } catch { return; }
    const host = url.hostname; // exact host check: endsWith('facebook.com') also accepts evilfacebook.com
    if (url.protocol !== 'https:' || (host !== 'facebook.com' && !host.endsWith('.facebook.com'))) return;
    const raw = typeof e.data === 'string' ? e.data : JSON.stringify(e.data);
    let data; try { data = JSON.parse(raw); } catch { return; }
    if (data.type !== 'WA_EMBEDDED_SIGNUP') return;
    if (data.event === 'CANCEL' || data.event === 'ERROR') return show('Not connected: ' + raw);
    sessionEvent = raw; submit(); // keep ids as strings: never round-trip them through JS numbers
  });

  function connect() {
    FB.login((r) => { if (r.authResponse) { code = r.authResponse.code; submit(); } }, attempt.options);
  }

  function submit() { // the code lives 30 seconds: post as soon as both halves are here
    if (sent || !code || !sessionEvent) return;
    sent = true;
    const pin = document.getElementById('pin').value || null; // the merchant's own PIN: never logged
    fetch('/whatsapp/connect/callback', { method: 'POST', headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ state: attempt.state, code, event: sessionEvent, pin }) }).then((r) => r.text()).then(show);
  }
  function show(text) { document.getElementById('result').textContent = text; }
</script>
<label>Two-step verification PIN of the number (6 digits: the current one, or the one to set)
  <input id="pin" type="password" inputmode="numeric" pattern="[0-9]{6}" maxlength="6" autocomplete="off"></label>
<button id="connect" onclick="connect()" disabled>Connect WhatsApp</button><pre id="result"></pre>
```

Serve `version` from `ApiVersion::DEFAULT` (the example fills it in), and
the page over HTTPS from an allowed domain.
