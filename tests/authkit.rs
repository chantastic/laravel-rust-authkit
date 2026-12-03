use app::models::User;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::auth::social::{self, Provider};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

fn ada() -> social::FakeUser {
    social::User::fake("user_01ADA")
        .name("Ada Lovelace")
        .verified_email("ada@example.com")
        .raw(json!({ "session_id": "session_01ADA", "organization_id": null }))
}

#[laravel::test]
async fn guests_are_sent_to_authkit_from_the_dashboard(app: Application) {
    let social = social::fake();

    app.get("/dashboard").await.assert_redirect_to("/login");
    app.get("/login").await.assert_redirect();

    social.assert_redirected("workos");
}

#[laravel::test]
async fn people_sign_up_through_authkit(app: Application) {
    let _social = social::fake().with("workos", ada());

    let response = app.get("/authenticate").await;

    response
        .assert_redirect_to("/dashboard")
        .assert_authenticated()
        .assert_session_has("workos_session_id", "session_01ADA");
    app.assert_database_has(
        "users",
        json!({ "email": "ada@example.com", "provider": "workos", "provider_id": "user_01ADA" }),
    )
    .await;
}

#[laravel::test]
async fn returning_users_are_found_by_their_workos_id(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        email: "old-address@example.com",
        provider: Provider::new("workos"),
        provider_id: "user_01ADA",
    })
    .await?;
    let _social = social::fake().with("workos", ada());

    app.get("/authenticate").await.assert_authenticated_as(&user);
    app.assert_database_count("users", 1).await;

    Ok(())
}

#[laravel::test]
async fn unverified_emails_cannot_take_over_existing_accounts(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "ada@example.com", provider: None::<Provider>, provider_id: None::<String> })
        .await?;
    let _social = social::fake().with(
        "workos",
        social::User::fake("user_01EVE")
            .name("Eve")
            .unverified_email("ada@example.com"),
    );

    app.get("/authenticate").await.assert_redirect_to("/").assert_guest();

    Ok(())
}

#[laravel::test]
async fn cancelling_at_authkit_returns_home(app: Application) {
    let _social = social::fake().denied("workos");

    app.get("/authenticate").await.assert_redirect_to("/").assert_guest();
}

#[laravel::test]
async fn logging_out_also_ends_the_authkit_session(app: Application) {
    let _social = social::fake().with("workos", ada());
    let login = app.get("/authenticate").await;

    let logout = app.post("/logout").with_cookies_from(&login).await;

    logout.assert_redirect_to("https://api.workos.com/user_management/sessions/logout?session_id=session_01ADA&return_to=http%3A%2F%2Flocalhost%3A8000%2F");
    app.get("/dashboard")
        .with_cookies_from(&logout)
        .await
        .assert_redirect_to("/login");
}

fn access_token(expires_in_seconds: i64) -> String {
    let exp = laravel::now().timestamp().as_second() + expires_in_seconds;
    let claims = URL_SAFE_NO_PAD.encode(json!({ "sub": "user_01ADA", "sid": "session_01ADA", "exp": exp }).to_string());

    format!("eyJhbGciOiJSUzI1NiJ9.{claims}.signature")
}

fn authkit_session(access_token: String) -> serde_json::Value {
    json!({ "workos_access_token": access_token, "workos_refresh_token": "refresh_01" })
}

#[laravel::test]
async fn live_authkit_sessions_reach_the_dashboard(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let http = client::fake().prevent_stray_requests();

    app.get("/dashboard")
        .acting_as(&user)
        .with_session(authkit_session(access_token(300)))
        .await
        .assert_ok();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn expired_access_tokens_are_refreshed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let fresh = access_token(300);
    let http = client::fake().prevent_stray_requests().with(
        "api.workos.com/user_management/authenticate",
        json!({ "access_token": fresh, "refresh_token": "refresh_02" }),
    );

    app.get("/dashboard")
        .acting_as(&user)
        .with_session(authkit_session(access_token(-1)))
        .await
        .assert_ok()
        .assert_session_has("workos_refresh_token", "refresh_02");

    http.assert_sent(|request| {
        request.data()["grant_type"] == "refresh_token" && request.data()["refresh_token"] == "refresh_01"
    });

    Ok(())
}

#[laravel::test]
async fn revoked_authkit_sessions_are_logged_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let _http = client::fake().prevent_stray_requests().with(
        "api.workos.com/user_management/authenticate",
        client::response()
            .status(400)
            .json(json!({ "error": "invalid_grant", "error_description": "Session has already ended." })),
    );

    app.get("/dashboard")
        .acting_as(&user)
        .with_session(authkit_session(access_token(-1)))
        .await
        .assert_redirect_to("/")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn sessions_without_authkit_tokens_are_logged_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/")
        .assert_guest();

    Ok(())
}
