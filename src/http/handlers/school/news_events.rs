use laravel::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

use crate::models::NewsEvent;
use crate::support::school_cache::{safe_remember, sha256_hex};
use crate::support::tenant::{query_param, resolve_school_id, sanitized_limit, sanitized_page};

pub async fn index(request: Request) -> laravel::Result<Response> {
    let school_id = match resolve_school_id(&request) {
        Ok(id) => id,
        Err(response) => return Ok(response),
    };

    let page = sanitized_page(query_param(&request, "page").and_then(|v| v.parse::<i64>().ok()));
    let limit = sanitized_limit(
        query_param(&request, "limit").and_then(|v| v.parse::<i64>().ok()),
        10,
        50,
    );
    let search = query_param(&request, "search")
        .map(|s| s.chars().take(200).collect::<String>())
        .unwrap_or_default();
    let filter = match query_param(&request, "filter").as_deref() {
        Some("upcoming") => "upcoming",
        Some("past") => "past",
        _ => "all",
    };

    let cache_key = format!(
        "public_api:news_events:{school_id}:p{page}:l{limit}:f{filter}:s:{}",
        sha256_hex(&search)
    );

    let news_events = safe_remember(&cache_key, 120.seconds(), || async {
        let mut query = NewsEvent::query().filter(NewsEvent::school_id.eq(school_id));

        if !search.is_empty() {
            query =
                query.filter(NewsEvent::title.contains(&search) | NewsEvent::content.path("body").contains(&search));
        }

        let now = laravel::now();
        if filter == "upcoming" {
            query = query.filter(NewsEvent::event_date.ge(&now));
        } else if filter == "past" {
            query = query.filter(NewsEvent::event_date.lt(&now));
        }

        let paginator = query
            .order_by(NewsEvent::event_date.desc())
            .order_by(NewsEvent::uuid.desc())
            .paginate(limit)
            .await?;

        Ok(serde_json::to_value(&paginator)?)
    })
    .await?;

    Ok(Json(json!({
        "success": true,
        "data": news_events,
    }))
    .into_response())
}
