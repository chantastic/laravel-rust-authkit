# Friction log: WorkOS AuthKit × Laravel for Rust

Context: Laravel for Rust (`laravel-rust` 0.1.5, Laravel CLI 0.4.0) launched 2026-12-01. I wired WorkOS AuthKit into a fresh app via the framework's `social::Driver` trait, then tested it against a real **unclaimed** WorkOS environment provisioned with `workos profile provision` (CLI 0.24.0).

Bottom line: **AuthKit and Laravel for Rust work together**. Everything below was verified against the real API: token refresh after the ~5 min access-token expiry, and logout-on-revoke via `POST /user_management/sessions/revoke`. Login, sign-up, the callback, the user fetch, session refresh, and the AuthKit session-ending redirect all work. The issues below are papercuts, but #1 breaks logout in the "unclaimed" demo path.

## Ranked by severity

### 1. Logout fails in a fresh unclaimed environment (`app-homepage-url-not-found`)

- `GET /user_management/sessions/logout?session_id=…` → `302 {authkit_domain}/api/logout` → `307 https://error.workos.com/user_management/app-homepage-url-not-found`
- Unclaimed environments have no app homepage URL. ~~The only ways to set one require a dashboard login (see #2).~~
- **Correction (2026-12-02):** the environment's API key *can* set it: `PUT /user_management/app_homepage_url {"url": "http://localhost:8000"}` returns `200`, and logout then lands on the app. `workos install` already calls this endpoint, but `profile provision` doesn't, and it isn't in `workos api ls`. Found during the [Laravel for Go run](https://github.com/chantastic/laravel-go-authkit/blob/main/notes/FRICTION_LOG.md), which has the details. The fix is `npx workos api /user_management/app_homepage_url -X PUT -d '{"url":"http://localhost:8000"}'`.
- Adding `return_to=http://localhost:8000/` changes nothing: same redirect chain, same error. **`return_to` is silently ignored** (presumably because no logout redirect is allowlisted). There's no error or hint saying why.
- The session *is* ended, so it's safe, but the user lands on an error page.
- Repro: `notes/media/02-login-to-dashboard-then-logout-error.mp4`, `notes/media/03-full-flow-return-to-ignored.mp4`, `notes/media/logout-homepage-error.png`
- Asks:
  - Default the homepage URL (or allow `return_to=http://localhost:*`) on unclaimed/sandbox environments.
  - Or give `workos profile provision` flags such as `--homepage-url` and `--redirect-uri`.
  - When `return_to` is rejected, say so in the error page or in a query param.

### 2. The CLI's `config` commands don't work in unclaimed environments

- `workos config redirect add …` and `workos config homepage-url set …` fail with `auth_required` even when `WORKOS_API_KEY` is set:
  > "WORKOS_API_KEY is set, but this command uses your WorkOS dashboard session and does not accept API keys."
- The same error JSON's `recovery.hints` says: *"Or set WORKOS_API_KEY before invoking the CLI."* That contradicts the message.
- Workaround for redirect URIs: the public API works with the env's API key (`POST /user_management/redirect_uris {"uri": "…"}` → 201). The CLI could fall back to it.
- ~~There's no API workaround for the homepage URL or logout URIs, so #1 can't be fixed without claiming the environment.~~ **Correction:** the homepage URL can be set with the API key (see #1). I still found no API-key endpoint for logout redirect URIs, so `return_to` stays ignored.

### 3. Typing an `@example.com` address in an unclaimed env lands on "Sign in to WorkOS"

- Unclaimed environments come with a "Test Organization" that owns `example.com` and a Test IdP SSO connection.
- `ada@example.com` (the most common demo email there is) gets routed to SSO, which bounces to **signin.workos.com, "Sign in to WorkOS"**. To a viewer, that looks like the *app* is asking for a WorkOS dashboard login.
- Repro: `notes/media/01-gotcha-example-com-routes-to-test-sso.mp4`
- Asks: label the test SSO hop ("You're signing in through the Test Identity Provider…"), or document `example.com` as reserved for the seeded test org in the "temporary environment" banner or docs.

### 4. Error page copy on logout says "Couldn't sign in"

- The `app-homepage-url-not-found` page says "Couldn't sign in. If you are not sure what happened, please contact your organization admin." But the user was signing *out*.

### 5. AuthKit's code exchange isn't a standard OAuth/OIDC token response, so generic OAuth clients need vendor code

- `/user_management/authenticate` accepts a standard form-encoded `authorization_code` exchange with PKCE. Laravel's generic OAuth client worked unchanged, and the empty `scope=` param was accepted.
- But the response has `user` inline and no `id_token`, and there's no userinfo endpoint for User Management tokens. A generic client that only sees standard fields (Laravel's `Tokens` exposes `access_token` and `id_token`) needs a second call, `GET /user_management/users/{sub}` with the API key.
- Ask: when `scope=openid` is requested, return a standard `id_token` (email, email_verified, name, picture). Then AuthKit works with *any* OIDC client, including Laravel for Rust's built-in `tokens.id_token()` path, without WorkOS-specific code.

### 6. There's no first-party story for Laravel for Rust yet

- `laravel new --workos` exists, but only under "PHP options". `laravel new --rust` has no auth scaffolding at all.
- Laravel PHP ships `laravel/workos` (login, authenticate, logout, `ValidateSessionWithWorkOS`). The Rust equivalent here is ~165 lines (`src/services/workos.rs`) plus 3 handlers and a middleware, so it's very packageable.
- Opportunity: a `laravel-rust` WorkOS provider (upstream, or as a crate), or a WorkOS-maintained Rust starter-kit variant.

## Notes for the Laravel for Rust team (FYI, not AuthKit)

- `social::Tokens` doesn't expose the raw token response, so providers that return the profile inline (WorkOS, Slack, …) need an extra request.
- `social::User::fake(..)` can't set the token or refresh token, so tests for refresh-token flows have to seed the session by hand.
- A `#[middleware] fn foo` can't live in a module also named `foo` (E0255). Minor, but confusing on first contact.
- New apps default to PostgreSQL (PHP defaults to SQLite). I switched to SQLite, and `ALTER … change()` worked fine on SQLite.

## What worked well (good video material)

- The Laravel `social::Driver` trait handles state, PKCE, session binding, the token exchange, the `409 X-Inertia-Location` for Inertia `<Link>`s, and test fakes. The AuthKit driver is 3 URLs plus a profile mapping.
- The same `.env` keys as the PHP starter kit work (`WORKOS_CLIENT_ID`, `WORKOS_API_KEY`, `WORKOS_REDIRECT_URL`) via a 20-line `social` config-section override.
- `workos profile provision` produced working creds in seconds, with no account needed. Login worked on the first real try.
