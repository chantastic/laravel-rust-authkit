<img src="assets/icon.svg" width="64" height="64" alt="">

# laravel-rust-authkit

[WorkOS AuthKit](https://authkit.com) in a [Laravel for Rust](https://laravel.com/rust) app (`laravel-rust` 0.1.5), built the day after launch.

AuthKit plugs into Laravel's social login as a custom `social::Driver`, so the framework handles OAuth state, PKCE, the session, and test fakes. It uses the same `.env` keys and routes as Laravel's PHP WorkOS starter kit.

| Route | What it does |
| --- | --- |
| `GET /login` | Redirects to AuthKit (also where `Authenticate` sends guests) |
| `GET /register` | Redirects to AuthKit's sign-up screen |
| `GET /authenticate` | AuthKit callback: finds, links, or creates the user and logs them in |
| `GET /dashboard` | Protected. `validate_workos_session` refreshes the AuthKit session or logs out |
| `POST /logout` | Logs out locally, then ends the AuthKit session |

## Setup

```sh
npm install
laravel key:generate   # creates .env from .env.example with a fresh APP_KEY
# then fill in WORKOS_CLIENT_ID and WORKOS_API_KEY in .env
laravel migrate
laravel dev
```

No WorkOS account? `npx workos profile provision --json` creates an unclaimed environment and prints its API key and client ID.

In the WorkOS dashboard (or `POST /user_management/redirect_uris` with your API key), set:

- Redirect URI: `http://localhost:8000/authenticate`
- App homepage URL: `http://localhost:8000` (AuthKit sends users here after logout)

## Where things are

- `src/services/workos.rs`: the AuthKit driver, logout URL, and session token refresh
- `src/config/social.rs`: maps `WORKOS_API_KEY` onto social login's client secret
- `src/http/handlers/sessions.rs`: login, callback, logout
- `src/http/middleware/workos_session.rs`: port of PHP's `ValidateSessionWithWorkOS`
- `tests/authkit.rs`: feature tests using `social::fake()` and `client::fake()`
- `notes/`: [friction log](notes/FRICTION_LOG.md), video notes, and recordings

```sh
cargo test
```
