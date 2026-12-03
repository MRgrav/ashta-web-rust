use laravel::http::StatusCode;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::ToSpan;
use serde_json::json;

use crate::models::BasicPage;
use crate::support::school_cache::{safe_remember_model, sha256_hex};
use crate::support::tenant::error_json;

#[laravel::query]
pub struct PageQuery {
    #[validate(required, max_length(512))]
    pub slug: String,
    #[validate(required)]
    pub school_id: Uuid,
}

pub async fn show(Query(query): Query<PageQuery>) -> laravel::Result<Response> {
    let cache_key = format!("api:page:{}:{}", query.school_id, sha256_hex(&query.slug));
    let school_id = query.school_id;
    let slug = query.slug;

    let page = safe_remember_model(&cache_key, 300.seconds(), || async {
        BasicPage::query()
            .filter(BasicPage::school_id.eq(school_id) & BasicPage::slug.eq(&slug))
            .first()
            .await
    })
    .await?;

    let Some(page) = page else {
        return Ok(error_json(StatusCode::NOT_FOUND, "Page not found."));
    };

    Ok(Json(json!({
        "success": true,
        "data": page,
    }))
    .into_response())
}
