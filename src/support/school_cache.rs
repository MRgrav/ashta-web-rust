use std::future::Future;

use laravel::cache;
use laravel::time::Span;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use sha2::{Digest, Sha256};

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

pub async fn safe_remember<T, F, Fut>(key: &str, ttl: Span, fallback: F) -> laravel::Result<T>
where
    T: Serialize + DeserializeOwned + Send,
    F: FnOnce() -> Fut,
    Fut: Future<Output = laravel::Result<T>>,
{
    match cache::get::<T>(key).await {
        Ok(Some(cached)) => return Ok(cached),
        Ok(None) => {}
        Err(error) => {
            tracing::warn!(cache_key = key, %error, "Cache read failed; falling back to database");
            return fallback().await;
        }
    }

    let fresh = fallback().await?;

    if let Err(error) = cache::put(key, &fresh, ttl).await {
        tracing::warn!(cache_key = key, %error, "Cache write failed; returning uncached value");
    }

    Ok(fresh)
}

pub async fn safe_remember_model<M, F, Fut>(key: &str, ttl: Span, fallback: F) -> laravel::Result<Option<Value>>
where
    M: Serialize + Send,
    F: FnOnce() -> Fut,
    Fut: Future<Output = laravel::Result<Option<M>>>,
{
    match cache::get::<Value>(key).await {
        Ok(Some(cached)) => return Ok(Some(cached)),
        Ok(None) => {}
        Err(error) => {
            tracing::warn!(cache_key = key, %error, "Cache read failed; falling back to database");
            let fresh = fallback().await?;
            return Ok(fresh.map(serde_json::to_value).transpose()?);
        }
    }

    let Some(model) = fallback().await? else {
        return Ok(None);
    };

    let json_val = serde_json::to_value(&model)?;
    if let Err(error) = cache::put(key, &json_val, ttl).await {
        tracing::warn!(cache_key = key, %error, "Cache write failed; returning uncached value");
    }

    Ok(Some(json_val))
}
