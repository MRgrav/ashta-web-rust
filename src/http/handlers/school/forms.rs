use laravel::http::StatusCode;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::ToSpan;
use serde_json::json;

use crate::models::DynamicForm;
use crate::support::school_cache::safe_remember_model;
use crate::support::tenant::{error_json, resolve_school_id};

pub async fn show(Params(uuid): Params<Uuid>, request: Request) -> laravel::Result<Response> {
    let school_id = match resolve_school_id(&request) {
        Ok(id) => id,
        Err(response) => return Ok(response),
    };

    let cache_key = format!("public_api:form_schema:{school_id}:{uuid}");

    let form = safe_remember_model(&cache_key, 300.seconds(), || async {
        DynamicForm::query()
            .filter(DynamicForm::school_id.eq(school_id) & DynamicForm::uuid.eq(uuid) & DynamicForm::is_active.eq(true))
            .first()
            .await
    })
    .await?;

    let Some(form) = form else {
        return Ok(error_json(
            StatusCode::NOT_FOUND,
            "Active dynamic form not found matching the provided UUID.",
        ));
    };

    Ok(Json(json!({
        "success": true,
        "data": form,
    }))
    .into_response())
}
