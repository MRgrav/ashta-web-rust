use laravel::http::StatusCode;
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

use crate::models::SchoolConfig;
use crate::support::school_cache::safe_remember_model;
use crate::support::tenant::{error_json, resolve_school_id};

pub async fn show(request: Request) -> laravel::Result<Response> {
    let school_id = match resolve_school_id(&request) {
        Ok(id) => id,
        Err(response) => return Ok(response),
    };

    let cache_key = format!("public_api:config:{school_id}");

    let config = safe_remember_model(&cache_key, 300.seconds(), || async {
        SchoolConfig::query()
            .filter(SchoolConfig::uuid.eq(school_id))
            .first()
            .await
    })
    .await?;

    let Some(config) = config else {
        return Ok(error_json(
            StatusCode::NOT_FOUND,
            "School configuration not found matching the provided UUID.",
        ));
    };

    Ok(Json(json!({
        "success": true,
        "data": config,
    }))
    .into_response())
}
