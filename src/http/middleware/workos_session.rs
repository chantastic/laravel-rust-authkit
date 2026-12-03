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
