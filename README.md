<img src="assets/icon.svg" width="64" height="64" alt="">

# WorkOS AuthKit for Laravel for Rust

Laravel for Rust ships without login pages. This repo adds [WorkOS AuthKit](https://authkit.com) to a fresh [Laravel for Rust](https://laravel.com/rust) app: hosted sign-in, sign-up, SSO, passkeys, and MFA, in about 165 lines of Rust. It uses the same `.env` keys and routes as Laravel's PHP WorkOS starter kit.

[![Laravel for Rust & Go Ship Without Login. Here's the Fix](https://img.youtube.com/vi/_zDYt-bOytk/maxresdefault.jpg)](https://youtu.be/_zDYt-bOytk)

▶ **[Watch: Laravel for Rust & Go Ship Without Login. Here's the Fix](https://youtu.be/_zDYt-bOytk)**

## Add AuthKit to your app

The quickest way is to give your coding agent the skill in this repo. It has every file, the WorkOS setup, the tests to write, and the gotchas we hit.

**Option 1: paste this prompt** into Claude Code, Codex, Cursor, or any agent that can fetch URLs:

```text
Add WorkOS AuthKit login to this Laravel for Rust app. Follow this skill:
https://raw.githubusercontent.com/chantastic/laravel-rust-authkit/main/skills/laravel-rust-authkit/SKILL.md
```

**Option 2: save the skill** into your app, then ask your agent to use it:

```sh
mkdir -p .agents/skills/laravel-rust-authkit && curl -fsSL \
  https://raw.githubusercontent.com/chantastic/laravel-rust-authkit/main/skills/laravel-rust-authkit/SKILL.md \
  -o .agents/skills/laravel-rust-authkit/SKILL.md
```

Apps from `laravel new --rust` keep their skills in `.agents/skills/`. For Claude Code, use `.claude/skills/` instead.

**Option 3: copy the whole skill** and paste it into your agent:

<details>
<summary><strong>SKILL.md</strong> (click to expand, then use the copy button)</summary>

````markdown
---
name: laravel-rust-authkit
description: Add WorkOS AuthKit login (hosted sign-in, sign-up, SSO, passkeys, MFA) to a Laravel for Rust app as a custom social login driver, with session refresh and logout. Use when someone asks to add auth, login, sign-up, SSO, or WorkOS to a Laravel for Rust (`laravel-rust` crate) app.
---

# WorkOS AuthKit for Laravel for Rust

Laravel for Rust ships sessions, guards, and social login, but new apps leave the login, registration, and logout pages up to you. This skill hands those pages to WorkOS AuthKit by plugging it into Laravel's social login as a custom `social::Driver`. The framework keeps doing OAuth state, PKCE, the token exchange, the session, and test fakes.

It mirrors Laravel's PHP WorkOS starter kit: same `.env` keys (`WORKOS_CLIENT_ID`, `WORKOS_API_KEY`, `WORKOS_REDIRECT_URL`), same routes (`/login`, `/authenticate`, `/logout`), and a port of `ValidateSessionWithWorkOS`.

Reference implementation: https://github.com/chantastic/laravel-rust-authkit (built against `laravel-rust` 0.1.5). The code below is copied from it.

## Before you start

- This is for a Laravel for Rust app created with `laravel new <name> --rust`. Check `Cargo.toml` for the `laravel-rust` dependency.
- The framework is new and its APIs may change. Check the installed version's docs for authentication and social login before writing code (in apps from `laravel new --rust`, the `writing-laravel-rust-apps` skill tells you where they are). If a type or method below doesn't exist in the installed version, follow the docs and keep the same design.
- Match the app's existing patterns. If the app already has a `users` table with other columns, or handlers named differently, adapt instead of overwriting.
- Never print, log, or commit `WORKOS_API_KEY` or `APP_KEY`. `.env` stays gitignored.

## How it works

1. `GET /login` redirects to AuthKit's hosted sign-in (`/user_management/authorize?provider=authkit`). `GET /register` does the same with `screen_hint=sign-up`.
2. AuthKit redirects back to `GET /authenticate` with a code. Laravel's generic OAuth client exchanges it at `/user_management/authenticate`. The WorkOS API key is the OAuth client secret.
3. The driver reads the user ID (`sub`) and session ID (`sid`) from the access token, then fetches the user from `/user_management/users/{id}`. The token response does include the user, but `social::Tokens` only exposes the access token.
4. The callback finds the user by WorkOS ID, links an existing account only by a **verified** email, or creates one. It logs them in and stores the AuthKit access and refresh tokens in the session.
5. On protected routes, `validate_workos_session` refreshes an expired access token. If the refresh fails because the session ended or was revoked in WorkOS, it logs the user out.
6. `POST /logout` logs out locally, then sends the browser to `/user_management/sessions/logout` so AuthKit ends its session too.

## 1. Get WorkOS credentials

If the user has a WorkOS account, use the environment's API key (`sk_…`) and client ID (`client_…`) from the dashboard. If not, this makes an unclaimed environment with no sign-up:

```sh
npx workos profile provision --json   # prints an API key, client ID, and AuthKit domain
```

Then register the redirect URI and the app homepage URL (where AuthKit sends people after logout). Both work with just the API key:

```sh
curl -X POST https://api.workos.com/user_management/redirect_uris \
  -H "Authorization: Bearer $WORKOS_API_KEY" -H "Content-Type: application/json" \
  -d '{"uri": "http://localhost:8000/authenticate"}'

curl -X PUT https://api.workos.com/user_management/app_homepage_url \
  -H "Authorization: Bearer $WORKOS_API_KEY" -H "Content-Type: application/json" \
  -d '{"url": "http://localhost:8000"}'
```

Use the app's real `APP_URL` instead of `http://localhost:8000` if it differs. Without the homepage URL, logout ends on WorkOS's `app-homepage-url-not-found` error page.

## 2. Dependencies and environment

Add these to `Cargo.toml` if they aren't there:

```toml
base64 = "0.22"
serde_json = "1"
url = "2"
```

Add to `.env` and `.env.example` (values only in `.env`):

```sh
WORKOS_CLIENT_ID=
WORKOS_API_KEY=
WORKOS_REDIRECT_URL="${APP_URL}/authenticate"
# Optional: where AuthKit sends users after logout. Defaults to the homepage URL set in WorkOS.
# WORKOS_LOGOUT_REDIRECT_URL="${APP_URL}"
```

## 3. Config

Add a `WorkOs` section to `src/config/services.rs`:

```rust
use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct WorkOs {
    #[env("WORKOS_API_URL", default = "https://api.workos.com")]
    pub api_url: String,
    #[env("WORKOS_LOGOUT_REDIRECT_URL")]
    pub logout_redirect_url: Option<String>,
}
```

Create `src/config/social.rs` (and add `mod social;` to `src/config/mod.rs`). It maps the PHP starter kit's env keys onto social login's credentials:

```rust
use laravel::config::social::{Credentials, Social};
use laravel::config::{self, Env};

use crate::services::workos;

// AuthKit uses the WorkOS API key as its OAuth client secret, so read the same variables as Laravel's PHP starter kits...
#[config::section]
fn social(env: &Env) -> Social {
    let mut social = Social::from_env(env);

    if let (Some(client_id), Some(api_key)) = (env.get("WORKOS_CLIENT_ID"), env.get("WORKOS_API_KEY")) {
        social.clients.insert(
            workos::PROVIDER.to_owned(),
            Credentials {
                client_id,
                client_secret: api_key,
                redirect: env.get("WORKOS_REDIRECT_URL"),
            },
        );
    }

    social
}
```

## 4. The AuthKit driver

Create `src/services/workos.rs` (add `pub mod workos;` to `src/services/mod.rs`, and `pub mod services;` to `src/lib.rs` if it isn't there):

```rust
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::auth::social::{self, Driver, Email, Profile, Tokens};
use laravel::http::client;
use laravel::session::Session;
use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;

use crate::config::services::WorkOs;

/// The name AuthKit is registered under with social login, and the prefix of its routes' state in the session.
pub const PROVIDER: &str = "workos";

/// WorkOS AuthKit as a social login driver: hosted sign-in, sign-up, SSO, passkeys, and Magic Auth.
pub struct AuthKit {
    pub api_url: String,
    pub api_key: String,
}

impl Driver for AuthKit {
    fn authorize_url(&self) -> String {
        format!("{}/user_management/authorize?provider=authkit", self.api_url)
    }

    fn token_url(&self) -> String {
        format!("{}/user_management/authenticate", self.api_url)
    }

    fn scopes(&self) -> &[&str] {
        &[]
    }

    // The token response already includes the user, but `Tokens` only exposes the access token, so fetch the user again...
    async fn user(&self, tokens: &Tokens<'_>) -> Result<Profile, social::Error> {
        let claims = access_token_claims(tokens.access_token())?;
        let user_id = claims["sub"]
            .as_str()
            .filter(|id| is_workos_id(id, "user_"))
            .ok_or_else(|| social::Error::Provider("WorkOS access token has no valid `sub`".to_owned()))?;

        let user: Value = client::get(format!("{}/user_management/users/{user_id}", self.api_url))
            .token(&self.api_key)
            .ensure_successful()
            .await
            .and_then(|response| response.json())
            .map_err(|error| social::Error::Provider(format!("couldn't fetch the WorkOS user: {error}")))?;

        Ok(profile(user, &claims))
    }
}

/// The AuthKit session's tokens, kept in the Laravel session so each request can confirm the AuthKit session is still alive.
#[derive(Debug, Clone, Deserialize)]
pub struct SessionTokens {
    pub access_token: String,
    pub refresh_token: String,
}

impl SessionTokens {
    pub fn from_session(session: &Session) -> Option<Self> {
        Some(Self {
            access_token: session.get("workos_access_token")?,
            refresh_token: session.get("workos_refresh_token")?,
        })
    }

    pub fn store(&self, session: &Session) {
        session.put("workos_access_token", &self.access_token);
        session.put("workos_refresh_token", &self.refresh_token);
    }

    pub fn is_expired(&self) -> bool {
        let expires_at = access_token_claims(&self.access_token)
            .ok()
            .and_then(|claims| claims["exp"].as_i64());

        expires_at.is_none_or(|exp| exp <= laravel::now().timestamp().as_second())
    }

    /// Trades the refresh token for new tokens, which fails once the AuthKit session has ended or been revoked.
    pub async fn refresh(&self) -> laravel::Result<Self> {
        let config = laravel::config();
        let api_url = &config.section::<WorkOs>().api_url;
        let credentials = config.social.client(PROVIDER).ok_or_else(|| {
            laravel::Error::msg("set WORKOS_CLIENT_ID and WORKOS_API_KEY to refresh AuthKit sessions")
        })?;

        let tokens = client::post(format!("{api_url}/user_management/authenticate"))
            .accept_json()
            .form([
                ("grant_type", "refresh_token"),
                ("client_id", &credentials.client_id),
                ("client_secret", &credentials.client_secret),
                ("refresh_token", &self.refresh_token),
            ])
            .ensure_successful()
            .await?
            .json()?;

        Ok(tokens)
    }
}

/// Where to send the browser after logging out locally, so AuthKit ends its session too. Without
/// `return_to`, AuthKit sends the browser to the app homepage URL set in the WorkOS dashboard.
pub fn logout_url(api_url: &str, session_id: &str, return_to: Option<&str>) -> Option<String> {
    if !is_workos_id(session_id, "session_") {
        return None;
    }

    let mut url = Url::parse(&format!("{api_url}/user_management/sessions/logout")).ok()?;
    url.query_pairs_mut().append_pair("session_id", session_id);
    if let Some(return_to) = return_to {
        url.query_pairs_mut().append_pair("return_to", return_to);
    }

    Some(url.into())
}

/// Maps a WorkOS user and its access token's claims onto a social login profile.
pub fn profile(user: Value, claims: &Value) -> Profile {
    let name = match user["name"].as_str() {
        Some(name) if !name.is_empty() => name.to_owned(),
        _ => [&user["first_name"], &user["last_name"]]
            .iter()
            .filter_map(|part| part.as_str())
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
    };

    Profile {
        id: user["id"].as_str().unwrap_or_default().to_owned(),
        name: (!name.is_empty()).then_some(name),
        nickname: None,
        email: user["email"].as_str().map(|address| Email {
            address: address.to_owned(),
            verified: user["email_verified"] == true,
        }),
        avatar: user["profile_picture_url"].as_str().map(str::to_owned),
        raw: json!({
            "user": user,
            "session_id": claims["sid"],
            "organization_id": claims["org_id"],
        }),
    }
}

// The token came straight from WorkOS over TLS in exchange for our API key, so its claims are trusted without checking the signature...
fn access_token_claims(token: &str) -> Result<Value, social::Error> {
    token
        .split('.')
        .nth(1)
        .and_then(|payload| URL_SAFE_NO_PAD.decode(payload).ok())
        .and_then(|json| serde_json::from_slice::<Value>(&json).ok())
        .filter(Value::is_object)
        .ok_or_else(|| social::Error::Provider("WorkOS returned an unreadable access token".to_owned()))
}

fn is_workos_id(id: &str, prefix: &str) -> bool {
    id.strip_prefix(prefix)
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric()))
}
```

Register it in `src/app.rs`, in `Application::configure()`:

```rust
use crate::config::services::WorkOs;
use crate::services::workos::{self, AuthKit};

// ...
        .with_services(|app| {
            app.social().extend(workos::PROVIDER, |config| AuthKit {
                api_url: config.section::<WorkOs>().api_url.clone(),
                api_key: config
                    .social
                    .client(workos::PROVIDER)
                    .map(|client| client.client_secret.clone())
                    .unwrap_or_default(),
            });
        })
```

## 5. Users table and model

Add a migration, such as `database/migrations/<date>_add_workos_to_users_table.rs`. Passwords become optional because AuthKit owns them:

```rust
use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("password").nullable().change();
            table.string("provider").nullable();
            table.string("provider_id").nullable();
            table.text("avatar").nullable();

            table.unique(["provider", "provider_id"]);
        })
        .await
}
```

Add the matching fields to the `User` model in `src/models/user.rs`, and make `password` optional:

```rust
use laravel::auth::social::Provider;

    #[serde(skip)]
    pub password: Option<PasswordHash>,
    pub provider: Option<Provider>,
    pub provider_id: Option<String>,
    pub avatar: Option<String>,
```

## 6. Handlers

`src/http/handlers/sessions.rs` holds login, the callback, and logout. `#[laravel::auth::page(login)]` makes `Authenticate` send guests here. This assumes `welcome::show` and a `dashboard::show` marked `#[laravel::auth::page(home)]`; swap in the app's own handlers.

```rust
use laravel::auth::Auth;
use laravel::auth::social;
use laravel::config::Section;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::config::services::WorkOs;
use crate::http::handlers::{dashboard, welcome};
use crate::models::User;
use crate::services::workos;

#[laravel::auth::page(login)]
pub async fn create() -> laravel::Result<Redirect> {
    social::redirect(workos::PROVIDER)
}

pub async fn store(auth: Auth<User>, session: Session) -> laravel::Result<Redirect> {
    let profile = match social::user(workos::PROVIDER).await {
        Ok(profile) => profile,
        Err(social::Error::Denied) => return Ok(redirect!(welcome::show)),
        Err(error) => return Err(error.into()),
    };

    let Some(user) = find_or_create_user(&profile).await? else {
        return Ok(redirect!(welcome::show).with("status", "We couldn't sign you in with that account."));
    };

    auth.login(&user).await?;
    if let Some(refresh_token) = &profile.token.refresh {
        let tokens = workos::SessionTokens {
            access_token: profile.token.access.clone(),
            refresh_token: refresh_token.clone(),
        };
        tokens.store(&session);
    }
    session.put("workos_session_id", profile.raw["session_id"].as_str());
    session.put("workos_organization_id", profile.raw["organization_id"].as_str());

    Ok(Redirect::intended(dashboard::show, ()))
}

pub async fn destroy(
    auth: Auth<User>,
    session: Session,
    inertia: Inertia,
    workos: Section<WorkOs>,
) -> laravel::Result<HttpResponse> {
    let session_id: Option<String> = session.get("workos_session_id");

    auth.logout().await?;
    inertia.clear_history();

    let url = session_id
        .and_then(|id| workos::logout_url(&workos.api_url, &id, workos.logout_redirect_url.as_deref()))
        .unwrap_or_else(|| "/".to_owned());

    Ok(inertia.location(url))
}

async fn find_or_create_user(profile: &social::User) -> laravel::Result<Option<User>> {
    let linked = User::first_where(User::provider.eq(&profile.provider) & User::provider_id.eq(&profile.id)).await?;

    if let Some(mut user) = linked {
        let name = profile.name.clone().unwrap_or_else(|| user.name.clone());
        update!(user {
            name,
            avatar: &profile.avatar
        })
        .await?;

        return Ok(Some(user));
    }

    let Some(email) = profile.email.as_ref().map(|email| email.address.as_str()) else {
        return Ok(None);
    };

    if let Some(mut user) = User::first_where(User::email.eq(email)).await? {
        if profile.verified_email().is_none() {
            return Ok(None);
        }

        if user.email_verified_at.is_none() {
            update!(user {
                password: None,
                email_verified_at: laravel::now()
            })
            .await?;
        }

        update!(user {
            provider: &profile.provider,
            provider_id: &profile.id,
            avatar: &profile.avatar
        })
        .await?;

        return Ok(Some(user));
    }

    let user = create!(User {
        name: profile.name.as_deref().unwrap_or(email),
        email,
        email_verified_at: profile.verified_email().map(|_| laravel::now()),
        provider: &profile.provider,
        provider_id: &profile.id,
        avatar: &profile.avatar,
    })
    .await?;

    Ok(Some(user))
}
```

`src/http/handlers/registrations.rs` opens AuthKit on its sign-up screen:

```rust
use laravel::auth::social;
use laravel::prelude::*;

use crate::services::workos;

pub async fn create() -> laravel::Result<Redirect> {
    social::provider(workos::PROVIDER)
        .with([("screen_hint", "sign-up")])
        .redirect()
}
```

Add both to `src/http/handlers/mod.rs`.

## 7. Session middleware

`src/http/middleware/workos_session.rs`, a port of PHP's `ValidateSessionWithWorkOS`. Export it from `src/http/middleware/mod.rs` with `mod workos_session;` and `pub use workos_session::validate_workos_session;`. The module can't be named the same as the function (E0255).

```rust
use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::User;
use crate::services::workos::SessionTokens;

/// Logs the user out once their AuthKit session ends, such as when it's revoked in the WorkOS dashboard.
#[middleware]
pub async fn validate_workos_session(
    auth: Auth<User>,
    session: Session,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let tokens = match SessionTokens::from_session(&session) {
        Some(tokens) if !tokens.is_expired() => Some(tokens),
        Some(tokens) => tokens
            .refresh()
            .await
            .inspect_err(|error| tracing::info!(%error, "AuthKit session ended"))
            .ok(),
        None => None,
    };

    let Some(tokens) = tokens else {
        auth.logout().await?;
        return Ok(Redirect::to("/").into_response());
    };

    tokens.store(&session);

    Ok(next.run(request).await)
}
```

## 8. Routes

In `src/routes/web.rs`:

```rust
use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{dashboard, registrations, sessions, welcome};
use crate::http::middleware::validate_workos_session;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route
        .middleware((RedirectIfAuthenticated, Throttle::per_minute(20)))
        .group(|route| {
            route.get("/login", sessions::create);
            route.get("/register", registrations::create);
            route.get("/authenticate", sessions::store);
        });

    route
        .middleware((Authenticate, validate_workos_session))
        .group(|route| {
            route.get("/dashboard", dashboard::show);
        });

    route.post("/logout", sessions::destroy).middleware(Authenticate);

    route.fallback(async || laravel::abort(404));
}
```

Put `validate_workos_session` on every route group that needs a signed-in user.

## 9. Frontend (Inertia)

- Link to `/login` and `/register` with Inertia `<Link>` or plain anchors. The driver answers Inertia requests with `409 X-Inertia-Location`, so the browser does a full redirect to AuthKit.
- Logout has to be a POST: `<Link href="/logout" method="post" as="button">Log out</Link>`.
- To show the user, share it from `HandleInertiaRequests::share`: `let user: Option<User> = request.user().await?;` then `auth => json!({ "user": user })`.

## 10. Tests

Set fake WorkOS env values in `src/testing.rs` (`WORKOS_API_KEY`, `WORKOS_CLIENT_ID`, `WORKOS_REDIRECT_URL`, `WORKOS_API_URL=https://api.workos.com`), then write feature tests with `social::fake()` and `client::fake()`. Cover:

- Guests hitting a protected page are sent to `/login`, which redirects to the `workos` provider.
- `/authenticate` creates a user, logs them in, and stores `workos_session_id`.
- Returning users are found by WorkOS ID even if their email changed.
- An **unverified** email can't take over an existing account.
- Cancelling at AuthKit (`social::fake().denied("workos")`) returns home as a guest.
- Logout redirects to `…/user_management/sessions/logout?session_id=…`.
- A live access token makes no HTTP calls. An expired one is refreshed. A failed refresh logs the user out.

The full test file: https://github.com/chantastic/laravel-rust-authkit/blob/main/tests/authkit.rs

## 11. Verify

```sh
cargo fmt && cargo clippy --all-targets && cargo test
laravel migrate
laravel dev
```

Open the app, click Log in, sign in on AuthKit, and confirm you land on the dashboard. Then log out and confirm you land back on the app.

## Gotchas

- **Logout ends on `app-homepage-url-not-found`:** the environment has no app homepage URL. Set it (step 1). `return_to` is silently ignored unless that URL is allowed in WorkOS.
- **`@example.com` emails go to "Sign in to WorkOS":** unclaimed environments seed a test organization that owns `example.com` with a test SSO connection. Use another domain for demo accounts.
- **`redirect_uri` errors at AuthKit:** the redirect URI must match `WORKOS_REDIRECT_URL` exactly, including port and path.
- **`workos config …` CLI commands fail with an API key:** they need a dashboard login. Use the API calls in step 1 instead.
- **Access tokens last about 5 minutes,** so refreshes happen often. That's expected.
````

</details>

No WorkOS account? You don't need one to try it. `npx workos profile provision` creates a temporary environment in a few seconds, and AuthKit is free for your first million monthly active users.

## How it works

AuthKit plugs into Laravel's built-in social login as a custom `social::Driver`. The framework handles OAuth state, PKCE, the token exchange, the session, and test fakes. The driver supplies three URLs and fetches the user.

```mermaid
sequenceDiagram
    participant B as Browser
    participant A as Laravel for Rust app
    participant W as WorkOS AuthKit
    B->>A: GET /login
    A-->>B: redirect to AuthKit (state + PKCE)
    B->>W: sign in (password, SSO, passkey…)
    W-->>B: redirect to /authenticate?code=…
    B->>A: GET /authenticate
    A->>W: exchange code (API key as client secret)
    A->>W: GET /user_management/users/{id}
    A-->>B: logged in, redirect to /dashboard
    Note over A,W: Each protected request: refresh an expired token,<br/>or log out if the AuthKit session was revoked
```

| Route | What it does |
| --- | --- |
| `GET /login` | Redirects to AuthKit (also where `Authenticate` sends guests) |
| `GET /register` | Redirects to AuthKit's sign-up screen |
| `GET /authenticate` | AuthKit callback: finds, links, or creates the user and logs them in |
| `GET /dashboard` | Protected. `validate_workos_session` refreshes the AuthKit session or logs out |
| `POST /logout` | Logs out locally, then ends the AuthKit session |

## Run this demo

```sh
git clone https://github.com/chantastic/laravel-rust-authkit && cd laravel-rust-authkit
npm install
laravel key:generate   # creates .env from .env.example with a fresh APP_KEY
npx workos profile provision --json   # or use keys from your WorkOS dashboard
# put WORKOS_CLIENT_ID and WORKOS_API_KEY in .env
laravel migrate
laravel dev
```

Then tell WorkOS where your app lives. Both calls work with just the API key:

```sh
curl -X POST https://api.workos.com/user_management/redirect_uris \
  -H "Authorization: Bearer $WORKOS_API_KEY" -H "Content-Type: application/json" \
  -d '{"uri": "http://localhost:8000/authenticate"}'

curl -X PUT https://api.workos.com/user_management/app_homepage_url \
  -H "Authorization: Bearer $WORKOS_API_KEY" -H "Content-Type: application/json" \
  -d '{"url": "http://localhost:8000"}'
```

Open http://localhost:8000 and click **Log in**. Run the tests with `cargo test` (17 tests, no network).

## Where things are

- [`src/services/workos.rs`](src/services/workos.rs): the AuthKit driver, logout URL, and session token refresh
- [`src/config/social.rs`](src/config/social.rs): maps `WORKOS_API_KEY` onto social login's client secret
- [`src/http/handlers/sessions.rs`](src/http/handlers/sessions.rs): login, callback, logout
- [`src/http/middleware/workos_session.rs`](src/http/middleware/workos_session.rs): port of PHP's `ValidateSessionWithWorkOS`
- [`tests/authkit.rs`](tests/authkit.rs): feature tests using `social::fake()` and `client::fake()`
- [`skills/laravel-rust-authkit/SKILL.md`](skills/laravel-rust-authkit/SKILL.md): the agent skill above
- [`notes/FRICTION_LOG.md`](notes/FRICTION_LOG.md): everything that tripped us up, with fixes

## Gotchas

- **Logout lands on `app-homepage-url-not-found`.** Set the app homepage URL (the `PUT` above).
- **`@example.com` emails go to "Sign in to WorkOS".** Temporary environments route `example.com` to a test SSO connection. Use another domain.
- **`workos config …` commands want a dashboard login.** Use the API calls above instead.

Details in the [friction log](notes/FRICTION_LOG.md).

## Using Laravel for Go?

Same idea, same routes, in Go: [chantastic/laravel-go-authkit](https://github.com/chantastic/laravel-go-authkit).

## Links

- [Laravel for Rust docs: authentication](https://laravel.com/rust/docs/authentication) and [social login](https://laravel.com/rust/docs/social-login)
- [Laravel's PHP starter kits with WorkOS](https://laravel.com/php/docs/starter-kits#workos)
- [AuthKit docs](https://workos.com/docs/authkit)
- [WorkOS on YouTube](https://www.youtube.com/@WorkOS)
