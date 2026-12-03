use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{formix, pages, school};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.get("/health", async || Json(json!({ "message": "hello", "status": "200" })));
    route.get("/hey", async || Json(json!({ "mes": "hello" })));

    route.get("/page", pages::show);
    route.get("/formix/{uuid}", formix::show);

    route.prefix("/school").group(|route| {
        route.get("/config", school::configs::show);
        route
            .get("/site-visits", school::site_visits::show)
            .middleware(Throttle::per_minute(60).bucket("school-site-visits"));
        route.get("/pages/{*slug}", school::pages::show);
        route.get("/notices", school::notices::index);
        route.get("/news-events", school::news_events::index);
        route.get("/gallery", school::gallery::index);
        route.get("/testimonials", school::testimonials::index);
        route.get("/forms/{uuid}", school::forms::show);
        route
            .post("/forms/{uuid}/submit", school::form_responses::store)
            .middleware(Throttle::per_minute(15).bucket("school-form-submit"));
    });
}
