# Video notes: "WorkOS AuthKit × Laravel for Rust (day 2)"

Working title ideas:
- "Laravel for Rust launched yesterday. Does AuthKit work with it?"
- "AuthKit in Laravel's new Rust framework: 165 lines"
- "I added WorkOS login to Laravel for Rust (no starter kit needed)"

Hook (≤15s): *"Laravel shipped a Rust framework yesterday. Laravel's PHP starter kits already have a WorkOS option, but the Rust one has no login at all. Let's see how hard it is to add AuthKit."*

## Assets captured (in `notes/media/`)

| File | What it shows | Use it for |
| --- | --- | --- |
| `welcome.png` | Stock Rust welcome page with our Log in / Register buttons | Cold open / B-roll |
| `authkit-sign-in.png` | Hosted AuthKit sign-in (unclaimed env, "temporary environment" banner) | Show the hand-off |
| `dashboard.png` | Dashboard after real AuthKit login: WorkOS user ID, AuthKit session ID | Payoff shot |
| `logout-homepage-error.png` | `app-homepage-url-not-found` after logout | Gotcha segment |
| `01-gotcha-example-com-routes-to-test-sso.mp4` | Typing `ada@example.com` → seeded Test SSO → "Sign in to WorkOS" | Gotcha segment (optional) |
| `02-login-to-dashboard-then-logout-error.mp4` | **Clean real login**: Log in → AuthKit → password → dashboard → Log out → error | Main demo |
| `03-full-flow-return-to-ignored.mp4` | Same flow with `return_to` set: still errors | Gotcha segment |
| `route-list.txt` | `laravel route:list` output | Terminal B-roll |
| `cargo-test.txt` | 17 passing tests | Terminal B-roll |

Still to capture (generate later):
- Terminal: `curl -fsSL https://laravel.com/install.sh | sh` → `laravel new authkit-demo --rust` (took ~40s here)
- Terminal: `laravel new --help` showing `--workos` under **PHP options** only
- Terminal: `npx workos profile provision` (creds appear in ~2s)
- Editor: `src/services/workos.rs` `impl Driver for AuthKit` (the 3 URLs), `src/config/social.rs`, `src/routes/web.rs`
- Terminal: `cargo test` (all green, ~0.1s for the feature tests)

## Beat sheet

1. **What shipped** (30s)
   - Laravel for Rust is built on Axum and Tokio, with routing, sessions, Inertia, and React out of the box.
   - `laravel new --help`: `--workos` is listed under *PHP options*. The Rust starter has a `users` table but no login routes.

2. **Scaffold** (45s)
   - `laravel new authkit-demo --rust` (~40s, compiles deps). The default DB is Postgres, so swap the `database-sqlite` feature in `Cargo.toml` and change two `.env` lines.
   - Agent tip: the app ships `AGENTS.md` and `.agents/skills/`, and the **docs are bundled in the crate** (`docs-path.sh`), version-matched.

3. **The key discovery: `social::Driver`** (60s)
   - Laravel for Rust has built-in social login (Google, GitHub, Microsoft) plus a trait for custom OAuth providers.
   - The framework handles state, PKCE, session binding, the token exchange, Inertia's external-redirect `409`, and test fakes.
   - AuthKit needs only:
     ```rust
     fn authorize_url(&self) -> String { format!("{}/user_management/authorize?provider=authkit", self.api_url) }
     fn token_url(&self)     -> String { format!("{}/user_management/authenticate", self.api_url) }
     fn scopes(&self) -> &[&str] { &[] }
     ```
   - Plus `user()`: decode the access token's `sub`/`sid`, then `GET /user_management/users/{id}`.
   - Point to make: WorkOS's authenticate endpoint accepted Laravel's generic form-encoded exchange + PKCE as-is.

4. **Same `.env` as the PHP starter kit** (30s)
   - Laravel's social login wants `WORKOS_CLIENT_SECRET`. AuthKit calls it the API key.
   - `src/config/social.rs` overrides the `social` config section so `WORKOS_CLIENT_ID`, `WORKOS_API_KEY`, and `WORKOS_REDIRECT_URL="${APP_URL}/authenticate"` work unchanged.
   - Same routes as the PHP kit: `GET /login`, `GET /authenticate`, `POST /logout`. Bonus: `GET /register` uses `screen_hint=sign-up`.

5. **Routes + handlers** (45s), in `src/routes/web.rs`
   - Guest group (`RedirectIfAuthenticated` + `Throttle`): `/login`, `/register`, `/authenticate`.
   - `#[laravel::auth::page(login)]` on the `/login` handler means `Authenticate` redirects guests straight to AuthKit.
   - Callback: find the user by `(provider, provider_id)` → else link by **verified** email → else create. Store `sid` and the tokens in the session.
   - Logout: local logout → `inertia.location(<AuthKit logout URL>)` so the AuthKit session ends too.

6. **Parity with PHP's `ValidateSessionWithWorkOS`** (30s)
   - The middleware checks the access token's `exp`. When expired, it refreshes with the refresh token. If refresh fails (session revoked in the dashboard), it logs out.
   - Verified against real AuthKit: after the ~5 min token expired, a reload refreshed it (new `jti`, same `sid`, +339ms). After `POST /user_management/sessions/revoke`, the next refresh failed and the user was logged out to `/login`.

7. **Tests** (30s)
   - `social::fake().with("workos", social::User::fake("user_01ADA")…)` plus `client::fake()` for the refresh endpoint. 17 tests, no network.

8. **Real AuthKit with zero signup** (60s)
   - `npx workos profile provision` creates an unclaimed environment, and its creds go in `.env`.
   - Redirect URI: `POST /user_management/redirect_uris` with the env API key (the CLI command needs a dashboard login).
   - Demo: play `02-login-…mp4`. Log in → hosted AuthKit → dashboard with the real `user_…` and `session_…` IDs.

9. **Gotchas segment** (45s). Honest, and makes good content:
   - `@example.com` belongs to the seeded Test Organization's SSO, so use another domain for demo users.
   - Logout in an unclaimed env → `app-homepage-url-not-found` (no homepage URL; `return_to` ignored). Fix: claim the env and set the homepage URL, or set it in the dashboard.

10. **Outro**
    - Repo link. "Laravel team: want a first-party WorkOS option for `--rust`? It's about 165 lines."

## Numbers worth saying on camera
- Laravel CLI 0.4.0, `laravel-rust` 0.1.5, Rust 1.100.1
- `laravel new … --rust`: ~40s. First `cargo build` after that: ~15s.
- Integration code: driver/service 165 lines (+80 lines of unit tests), handlers 141 lines, middleware 34, migration 14, config 23
- First compile attempt: 1 error (a borrow-checker complaint in the callback)
- Tests: 5 unit + 10 AuthKit feature tests + 2 stock = 17 green
