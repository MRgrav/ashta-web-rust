use laravel::cache;
use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

use crate::models::PageVisit;
use crate::support::school_cache::sha256_hex;
use crate::support::tenant::{resolve_client_ip, resolve_school_id};

pub async fn show(request: Request) -> laravel::Result<Response> {
    let school_id = match resolve_school_id(&request) {
        Ok(id) => id,
        Err(response) => return Ok(response),
    };

    let client_ip = resolve_client_ip(&request);
    let visit_key = format!("unique_visit:{school_id}:{}", sha256_hex(&client_ip));

    let already_counted = cache::has(&visit_key).await.unwrap_or(false);
    if !already_counted {
        let _ = cache::put(&visit_key, true, 24.hours()).await;

        let visit_result = create!(PageVisit {
            school_id,
            ip_address: client_ip,
        })
        .await;

        if visit_result.is_ok() {
            let _ = db::table("school_configs")
                .filter(col("uuid").eq(school_id) & col("site_visits").is_null())
                .update(values! { site_visits: 0i64 })
                .await;

            let _ = db::table("school_configs")
                .filter(col("uuid").eq(school_id))
                .increment("site_visits", 1i64)
                .await;
        }
    }

    let visits: i64 = db::table("school_configs")
        .filter(col("uuid").eq(school_id))
        .value::<Option<i64>>("site_visits")
        .await?
        .flatten()
        .unwrap_or(0);

    Ok(Json(json!({
        "success": true,
        "count": visits,
        "visits": visits,
        "data": {
            "site_visits": visits,
            "count": visits,
            "visits": visits,
        },
    }))
    .into_response())
}
