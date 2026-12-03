use laravel::http::StatusCode;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::ToSpan;
use serde_json::json;

use crate::models::DemoForm;
use crate::support::school_cache::safe_remember_model;
use crate::support::tenant::error_json;

pub async fn show(Params(uuid): Params<Uuid>) -> laravel::Result<Response> {
    let cache_key = format!("api:formix:{uuid}");

    let form = safe_remember_model(&cache_key, 300.seconds(), || async {
        DemoForm::query().filter(DemoForm::uuid.eq(uuid)).first().await
    })
    .await?;

    let Some(form) = form else {
        return Ok(error_json(StatusCode::NOT_FOUND, "Form not found."));
    };

    Ok(Json(json!({
        "form": form,
    }))
    .into_response())
}
