use laravel::http::StatusCode;
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

use crate::models::BasicPage;
use crate::support::school_cache::{safe_remember_model, sha256_hex};
use crate::support::tenant::{error_json, resolve_school_id};

pub async fn show(Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    let school_id = match resolve_school_id(&request) {
        Ok(id) => id,
        Err(response) => return Ok(response),
    };

    let normalized = slug.trim_start_matches('/');
    if normalized.is_empty() || normalized.len() > 512 || normalized.contains("..") {
        return Ok(error_json(
            StatusCode::NOT_FOUND,
            "Page not found within this school context.",
        ));
    }

    let slug = normalized.to_owned();
    let cache_key = format!("public_api:page:{school_id}:{}", sha256_hex(&slug));

    let page = safe_remember_model(&cache_key, 300.seconds(), || async {
        BasicPage::query()
            .filter(BasicPage::school_id.eq(school_id) & BasicPage::slug.eq(&slug))
            .first()
            .await
    })
    .await?;

    let Some(page) = page else {
        return Ok(error_json(
            StatusCode::NOT_FOUND,
            "Page not found within this school context.",
        ));
    };

    Ok(Json(json!({
        "success": true,
        "data": page,
    }))
    .into_response())
}
