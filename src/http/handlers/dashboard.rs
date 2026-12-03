use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::User;

#[laravel::auth::page(home)]
pub async fn show(user: Authenticated<User>, session: Session) -> Page {
    inertia::render(
        "Dashboard",
        props! {
            workos => serde_json::json!({
                "userId": user.provider_id,
                "sessionId": session.get::<String>("workos_session_id"),
                "organizationId": session.get::<String>("workos_organization_id"),
            }),
        },
    )
}
