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
