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
