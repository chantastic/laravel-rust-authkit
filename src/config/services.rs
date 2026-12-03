use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct WorkOs {
    #[env("WORKOS_API_URL", default = "https://api.workos.com")]
    pub api_url: String,
    #[env("WORKOS_LOGOUT_REDIRECT_URL")]
    pub logout_redirect_url: Option<String>,
}
