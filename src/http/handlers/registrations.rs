use laravel::auth::social;
use laravel::prelude::*;

use crate::services::workos;

pub async fn create() -> laravel::Result<Redirect> {
    social::provider(workos::PROVIDER)
        .with([("screen_hint", "sign-up")])
        .redirect()
}
