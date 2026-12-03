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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_maps_a_workos_user_onto_a_profile() {
        let user = json!({
            "id": "user_01HXYZ",
            "email": "ada@example.com",
            "email_verified": true,
            "first_name": "Ada",
            "last_name": "Lovelace",
            "profile_picture_url": "https://example.com/ada.png",
        });
        let claims = json!({ "sub": "user_01HXYZ", "sid": "session_01ABC", "org_id": "org_01DEF" });

        let profile = profile(user, &claims);

        assert_eq!(profile.id, "user_01HXYZ");
        assert_eq!(profile.name.as_deref(), Some("Ada Lovelace"));
        assert_eq!(
            profile.email,
            Some(Email {
                address: "ada@example.com".into(),
                verified: true
            })
        );
        assert_eq!(profile.avatar.as_deref(), Some("https://example.com/ada.png"));
        assert_eq!(profile.raw["session_id"], "session_01ABC");
        assert_eq!(profile.raw["organization_id"], "org_01DEF");
    }

    #[test]
    fn it_prefers_the_full_name_when_workos_has_one() {
        let user = json!({ "id": "user_1", "name": "Ada King", "first_name": "Ada", "last_name": "Lovelace" });

        assert_eq!(profile(user, &json!({})).name.as_deref(), Some("Ada King"));
    }

    #[test]
    fn it_leaves_unverified_emails_unverified() {
        let profile = profile(
            json!({ "id": "user_1", "email": "a@b.c", "email_verified": false }),
            &json!({}),
        );

        assert_eq!(profile.name, None);
        assert!(!profile.email.unwrap().verified);
    }

    #[test]
    fn it_reads_the_access_token_claims() {
        let payload = URL_SAFE_NO_PAD.encode(r#"{"sub":"user_01HXYZ","sid":"session_01ABC"}"#);
        let token = format!("eyJhbGciOiJSUzI1NiJ9.{payload}.signature");

        let claims = access_token_claims(&token).unwrap();

        assert_eq!(claims["sub"], "user_01HXYZ");
        assert!(access_token_claims("not-a-jwt").is_err());
    }

    #[test]
    fn it_builds_the_logout_url() {
        assert_eq!(
            logout_url("https://api.workos.com", "session_01ABC", None).as_deref(),
            Some("https://api.workos.com/user_management/sessions/logout?session_id=session_01ABC"),
        );
        assert_eq!(
            logout_url(
                "https://api.workos.com",
                "session_01ABC",
                Some("http://localhost:8000/")
            )
            .as_deref(),
            Some(
                "https://api.workos.com/user_management/sessions/logout?session_id=session_01ABC&return_to=http%3A%2F%2Flocalhost%3A8000%2F"
            ),
        );
        assert_eq!(logout_url("https://api.workos.com", "session_01&evil=1", None), None);
    }
}
