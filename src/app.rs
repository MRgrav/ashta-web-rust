use laravel::Application;
use laravel::foundation::ApplicationBuilder;

use crate::config::services::ProxySettings;
use crate::http::middleware::api_security_headers;
use crate::routes;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_routing(|routing, _| {
            routing
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            if let Some(proxies) = config
                .section::<ProxySettings>()
                .trusted_proxies
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                && let Err(error) = middleware.try_trust_proxies(proxies.split(',').map(str::trim))
            {
                tracing::warn!(%error, "Invalid TRUSTED_PROXIES entry; ignoring trusted proxies");
            }

            middleware.api(|api| {
                api.append(api_security_headers);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
