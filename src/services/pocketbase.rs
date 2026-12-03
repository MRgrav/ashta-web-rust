use std::io::Cursor;
use std::path::Path;

use image::ImageFormat;
use image::imageops::FilterType;
use laravel::cache;
use laravel::crypt::{self, Cipher, Encrypter};
use laravel::http::UploadedFile;
use laravel::http::client::{self, Attachment};
use laravel::str::Uuid;
use laravel::time::ToSpan;
use serde::Deserialize;
use serde_json::{Value, json};
use thiserror::Error;

use crate::config::services::LegacyCrypto;
use crate::models::SchoolConfig;
use crate::support::tenant::is_valid_http_url;

const MAX_IMAGE_WIDTH: u32 = 1400;

#[derive(Debug, Error)]
pub enum PocketBaseError {
    #[error("PocketBase is not configured for this school.")]
    NotConfigured,
    #[error("PocketBase URL is invalid.")]
    InvalidUrl,
    #[error("PocketBase authentication failed.")]
    AuthenticationFailed,
    #[error("Failed to read uploaded file: {0}")]
    ReadFailed(#[from] std::io::Error),
    #[error("PocketBase upload failed with status {status}.")]
    UploadFailed { status: u16 },
    #[error("PocketBase request error: {0}")]
    Http(#[from] laravel::http::client::Error),
}

#[derive(Debug, Deserialize)]
struct AuthResponse {
    token: String,
}

#[derive(Debug, Deserialize)]
struct RecordResponse {
    id: String,
    file: String,
}

pub struct PocketBaseClient {
    pb_url: String,
    collection: String,
    admin_email: String,
    admin_password: String,
    school_id: Uuid,
}

impl PocketBaseClient {
    pub fn for_school(school: &SchoolConfig) -> Result<Self, PocketBaseError> {
        let config = laravel::config();
        let legacy_key = config.section::<LegacyCrypto>().old_app_key.as_deref();

        Self::for_school_with_legacy_key(school, legacy_key)
    }

    pub fn for_school_with_legacy_key(
        school: &SchoolConfig,
        legacy_key: Option<&str>,
    ) -> Result<Self, PocketBaseError> {
        let Some(pb_url) = school.pb_url.as_deref().map(str::trim).filter(|v| !v.is_empty()) else {
            return Err(PocketBaseError::NotConfigured);
        };
        let Some(collection) = school.pb_collection.as_deref().map(str::trim).filter(|v| !v.is_empty()) else {
            return Err(PocketBaseError::NotConfigured);
        };
        let Some(admin_email) = school
            .pb_admin_email
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        else {
            return Err(PocketBaseError::NotConfigured);
        };
        let Some(raw_password) = school.pb_admin_password.as_deref().filter(|v| !v.trim().is_empty()) else {
            return Err(PocketBaseError::NotConfigured);
        };

        if !is_valid_http_url(pb_url) {
            return Err(PocketBaseError::InvalidUrl);
        }

        let Some(admin_password) = decrypt_pb_password(raw_password, legacy_key) else {
            return Err(PocketBaseError::AuthenticationFailed);
        };

        Ok(Self {
            pb_url: pb_url.trim_end_matches('/').to_owned(),
            collection: collection.to_owned(),
            admin_email: admin_email.to_owned(),
            admin_password,
            school_id: school.uuid,
        })
    }

    fn token_cache_key(&self) -> String {
        format!("pb_token_{}", self.school_id)
    }

    async fn get_token(&self) -> Result<String, PocketBaseError> {
        let key = self.token_cache_key();
        if let Ok(Some(token)) = cache::get::<String>(&key).await {
            return Ok(token);
        }

        let token = self.authenticate().await?;
        let _ = cache::put(&key, &token, 24.hours()).await;
        Ok(token)
    }

    async fn authenticate(&self) -> Result<String, PocketBaseError> {
        let payload = json!({
            "identity": self.admin_email,
            "password": self.admin_password,
        });

        let superuser_url = format!("{}/api/collections/_superusers/auth-with-password", self.pb_url);
        match client::post(&superuser_url).timeout(10.seconds()).json(&payload).await {
            Ok(response) if response.successful() => {
                if let Ok(auth) = response.json::<AuthResponse>() {
                    return Ok(auth.token);
                }
            }
            Ok(_) => {}
            Err(error) => {
                tracing::warn!(school_id = %self.school_id, %error, "PocketBase superuser auth error");
            }
        }

        let admin_url = format!("{}/api/admins/auth-with-password", self.pb_url);
        let fallback = client::post(&admin_url).timeout(10.seconds()).json(&payload).await?;

        if fallback.successful()
            && let Ok(auth) = fallback.json::<AuthResponse>()
        {
            return Ok(auth.token);
        }

        tracing::error!(school_id = %self.school_id, status = fallback.status().as_u16(), "PocketBase authentication failed");
        Err(PocketBaseError::AuthenticationFailed)
    }

    pub async fn upload_file(
        &self,
        file: &UploadedFile,
        context: &str,
        record_id: &str,
    ) -> Result<Value, PocketBaseError> {
        let raw_bytes = file.bytes().await?;
        let detected_mime = file.content_type();
        let original_name = sanitize_filename(file.client_name());

        let (upload_bytes, upload_name, upload_mime) = if is_optimizable_image(detected_mime) {
            match optimize_image_to_webp(raw_bytes.clone(), MAX_IMAGE_WIDTH).await {
                Some(webp_bytes) => {
                    let webp_name = replace_extension_with_webp(&original_name);
                    (webp_bytes, webp_name, "image/webp")
                }
                None => (
                    raw_bytes,
                    original_name,
                    detected_mime.unwrap_or("application/octet-stream"),
                ),
            }
        } else {
            (
                raw_bytes,
                original_name,
                detected_mime.unwrap_or("application/octet-stream"),
            )
        };

        let token = self.get_token().await?;
        let response = self
            .send_upload(&token, &upload_bytes, &upload_name, upload_mime, context, record_id)
            .await?;

        let response = if response.status() == 401 {
            let _ = cache::forget(&self.token_cache_key()).await;
            let refreshed = self.authenticate().await?;
            let _ = cache::put(&self.token_cache_key(), &refreshed, 24.hours()).await;
            self.send_upload(&refreshed, &upload_bytes, &upload_name, upload_mime, context, record_id)
                .await?
        } else {
            response
        };

        if !response.successful() {
            let status = response.status().as_u16();
            tracing::error!(school_id = %self.school_id, context, status, "PocketBase file upload failed");
            return Err(PocketBaseError::UploadFailed { status });
        }

        let upload_size = upload_bytes.len();
        let record: RecordResponse = response.json()?;
        let url = format!(
            "{}/api/files/{}/{}/{}",
            self.pb_url, self.collection, record.id, record.file
        );

        Ok(json!({
            "url": url,
            "name": upload_name,
            "size": upload_size,
            "pb_record_id": record.id,
        }))
    }

    async fn send_upload(
        &self,
        token: &str,
        bytes: &[u8],
        filename: &str,
        mime: &str,
        context: &str,
        record_id: &str,
    ) -> Result<laravel::http::client::Response, PocketBaseError> {
        let url = format!("{}/api/collections/{}/records", self.pb_url, self.collection);
        let attachment = Attachment::from_data(bytes.to_vec(), filename).mime(mime);
        let school_id = self.school_id.to_string();
        let file_size = bytes.len().to_string();

        let response = client::post(&url)
            .token(token)
            .timeout(30.seconds())
            .attach("file", attachment)
            .form([
                ("school_id", school_id.as_str()),
                ("context", context),
                ("record_id", record_id),
                ("file_name", filename),
                ("file_size", file_size.as_str()),
            ])
            .await?;

        Ok(response)
    }
}

pub fn decrypt_pb_password(stored: &str, legacy_key: Option<&str>) -> Option<String> {
    if stored.trim().is_empty() {
        return None;
    }

    if let Ok(plain) = crypt::decrypt_string(stored) {
        return Some(plain);
    }

    if let Some(key) = legacy_key.map(str::trim).filter(|key| !key.is_empty())
        && let Ok(encrypter) = Encrypter::new(key.as_bytes(), Cipher::Aes256Cbc)
        && let Ok(plain) = encrypter.decrypt_string(stored)
    {
        return Some(plain);
    }

    // Never forward undecryptable Laravel ciphertext as a raw password...
    if looks_like_laravel_payload(stored) {
        tracing::error!("Failed to decrypt PocketBase password with APP_KEY or OLD_APP_KEY");
        return None;
    }

    Some(stored.to_owned())
}

fn looks_like_laravel_payload(value: &str) -> bool {
    value.len() > 40 && value.starts_with("eyJ")
}

fn is_optimizable_image(detected_mime: Option<&str>) -> bool {
    matches!(
        detected_mime,
        Some("image/jpeg" | "image/png" | "image/webp" | "image/gif")
    )
}

async fn optimize_image_to_webp(bytes: Vec<u8>, max_width: u32) -> Option<Vec<u8>> {
    tokio::task::spawn_blocking(move || {
        let mut image = image::load_from_memory(&bytes).ok()?;
        if image.width() > max_width {
            let ratio = f64::from(image.height()) / f64::from(image.width());
            let new_height = (ratio * f64::from(max_width)).round().max(1.0) as u32;
            image = image.resize_exact(max_width, new_height, FilterType::Lanczos3);
        }

        let mut output = Cursor::new(Vec::new());
        image.write_to(&mut output, ImageFormat::WebP).ok()?;
        Some(output.into_inner())
    })
    .await
    .ok()
    .flatten()
}

fn sanitize_filename(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("upload");
    let cleaned: String = base.chars().filter(|c| !c.is_control() && *c != '\0').collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "upload".to_owned()
    } else {
        cleaned
    }
}

fn replace_extension_with_webp(filename: &str) -> String {
    let stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("upload");
    format!("{stem}.webp")
}
