use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct LegacyCrypto {
    #[env("OLD_APP_KEY")]
    pub old_app_key: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct ProxySettings {
    #[env("TRUSTED_PROXIES")]
    pub trusted_proxies: Option<String>,
}
