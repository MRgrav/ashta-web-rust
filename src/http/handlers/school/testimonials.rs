use laravel::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

use crate::models::Testimonial;
use crate::support::school_cache::safe_remember;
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

    let cache_key = format!("public_api:testimonials:{school_id}:p{page}:l{limit}");

    let testimonials = safe_remember(&cache_key, 120.seconds(), || async {
        let paginator = Testimonial::query()
            .filter(Testimonial::school_id.eq(school_id))
            .order_by(Testimonial::created_at.desc())
            .order_by(Testimonial::uuid.desc())
            .paginate(limit)
            .await?;

        Ok(serde_json::to_value(&paginator)?)
    })
    .await?;

    Ok(Json(json!({
        "success": true,
        "data": testimonials,
    }))
    .into_response())
}
