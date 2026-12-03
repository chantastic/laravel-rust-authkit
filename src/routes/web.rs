use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{dashboard, registrations, sessions, welcome};
use crate::http::middleware::validate_workos_session;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route
        .middleware((RedirectIfAuthenticated, Throttle::per_minute(20)))
        .group(|route| {
            route.get("/login", sessions::create);
            route.get("/register", registrations::create);
            route.get("/authenticate", sessions::store);
        });

    route
        .middleware((Authenticate, validate_workos_session))
        .group(|route| {
            route.get("/dashboard", dashboard::show);
        });

    route.post("/logout", sessions::destroy).middleware(Authenticate);

    route.fallback(async || laravel::abort(404));
}
