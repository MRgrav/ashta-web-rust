use laravel::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

use crate::models::Notice;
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

    let cache_key = format!(
        "public_api:notices:{school_id}:p{page}:l{limit}:s:{}",
        sha256_hex(&search)
    );

    let notices = safe_remember(&cache_key, 120.seconds(), || async {
        let mut query = Notice::query().filter(Notice::school_id.eq(school_id) & Notice::is_active.eq(true));

        if !search.is_empty() {
            query = query.filter(Notice::title.contains(&search) | Notice::content.path("body").contains(&search));
        }

        let paginator = query
            .order_by(Notice::created_at.desc())
            .order_by(Notice::uuid.desc())
            .paginate(limit)
            .await?;

        Ok(serde_json::to_value(&paginator)?)
    })
    .await?;

    Ok(Json(json!({
        "success": true,
        "data": notices,
    }))
    .into_response())
}
