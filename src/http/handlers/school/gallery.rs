use laravel::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

use crate::models::ImageGallery;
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
        12,
        50,
    );

    let cache_key = format!("public_api:gallery:{school_id}:p{page}:l{limit}");

    let gallery = safe_remember(&cache_key, 120.seconds(), || async {
        let paginator = ImageGallery::query()
            .filter(ImageGallery::school_id.eq(school_id))
            .order_by(ImageGallery::created_at.desc())
            .order_by(ImageGallery::uuid.desc())
            .paginate(limit)
            .await?;

        Ok(serde_json::to_value(&paginator)?)
    })
    .await?;

    Ok(Json(json!({
        "success": true,
        "data": gallery,
    }))
    .into_response())
}
