use std::net::IpAddr;
use std::str::FromStr;

use laravel::http::StatusCode;
use laravel::prelude::*;
use laravel::str::Uuid;
use serde_json::json;

use crate::config::services::ProxySettings;

pub fn error_json(status: StatusCode, message: impl Into<String>) -> Response {
    (
        status,
        Json(json!({
            "success": false,
            "message": message.into(),
        })),
    )
        .into_response()
}

pub fn resolve_school_id(request: &Request) -> Result<Uuid, Response> {
    let raw = request
        .header("x-school-uuid")
        .or_else(|| request.header("x-school-id"))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .or_else(|| query_param(request, "school_uuid"))
        .or_else(|| query_param(request, "school_id"));

    let Some(raw) = raw else {
        return Err(error_json(
            StatusCode::BAD_REQUEST,
            "Tenant Scope Error: Please provide a valid school identifier. Pass 'X-School-UUID' in request headers or 'school_uuid' as a query parameter.",
        ));
    };

    Uuid::parse_str(&raw).map_err(|_| {
        error_json(
            StatusCode::BAD_REQUEST,
            "Tenant Scope Error: Invalid school UUID format.",
        )
    })
}

pub fn resolve_client_ip(request: &Request) -> String {
    let config = laravel::config();
    let trusts_proxies = config
        .section::<ProxySettings>()
        .trusted_proxies
        .as_deref()
        .is_some_and(|proxies| !proxies.trim().is_empty());

    // Trust edge-provided headers only when proxy forwarding is explicitly configured...
    if trusts_proxies
        && let Some(cf_ip) = request
            .header("cf-connecting-ip")
            .map(str::trim)
            .and_then(|value| IpAddr::from_str(value).ok())
    {
        return cf_ip.to_string();
    }

    request.ip().to_string()
}

pub fn sanitized_limit(limit: Option<i64>, default: u64, max: u64) -> u64 {
    let raw = limit.unwrap_or(default as i64);
    raw.clamp(1, max as i64) as u64
}

pub fn sanitized_page(page: Option<i64>) -> u64 {
    page.unwrap_or(1).max(1) as u64
}

pub fn query_param(request: &Request, key: &str) -> Option<String> {
    let query = request.uri().query()?;
    for pair in query.split('&') {
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        if percent_decode(k) == key {
            let decoded = percent_decode(v);
            let trimmed = decoded.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                    out.push((hi << 4) | lo);
                    i += 3;
                    continue;
                }
                out.push(b'%');
                i += 1;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }

    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

pub fn is_valid_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    (trimmed.starts_with("http://") || trimmed.starts_with("https://")) && !trimmed.chars().any(char::is_whitespace)
}
