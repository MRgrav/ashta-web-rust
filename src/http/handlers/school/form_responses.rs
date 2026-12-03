use std::sync::{Arc, Mutex, PoisonError};

use laravel::http::{StatusCode, UploadedFile};
use laravel::model::create;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::{Field, InputValue, Rule, RuleError, Rules, ValidatesRequest, ValidationRule};
use serde_json::{Map, Value, json};

use crate::models::{DynamicForm, DynamicFormResponse, SchoolConfig};
use crate::services::pocketbase::PocketBaseClient;
use crate::support::tenant::{error_json, resolve_school_id};

const MAX_FILE_SIZE_BYTES: u64 = 10 * 1024 * 1024;
const ALLOWED_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "gif", "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "zip", "rar",
    "csv", "mp4", "mp3",
];

struct CaptureResponses(Arc<Mutex<Option<InputValue>>>);

impl ValidationRule for CaptureResponses {
    fn implicit(&self) -> bool {
        true
    }

    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value {
            Some(value) if value.is_object() => {
                *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(value.clone());
                Ok(())
            }
            _ => Err(field.reject("The :attribute field is required and must be an object.")),
        }
    }
}

#[laravel::input]
pub struct SubmitFormInput {
    #[serde(skip)]
    pub responses: Arc<Mutex<Option<InputValue>>>,
}

impl ValidatesRequest for SubmitFormInput {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules.field(
            "responses",
            [Rule::custom(CaptureResponses(Arc::clone(&self.responses)))],
        ))
    }
}

pub async fn store(Params(uuid): Params<Uuid>, request: Request) -> laravel::Result<Response> {
    let school_id = match resolve_school_id(&request) {
        Ok(id) => id,
        Err(response) => return Ok(response),
    };

    let Some(form) = DynamicForm::query()
        .filter(DynamicForm::school_id.eq(school_id) & DynamicForm::uuid.eq(uuid) & DynamicForm::is_active.eq(true))
        .first()
        .await?
    else {
        return Ok(error_json(
            StatusCode::NOT_FOUND,
            "Active form not found matching the provided UUID.",
        ));
    };

    let input: SubmitFormInput = request.validate().await?;
    let captured = input.responses.lock().unwrap_or_else(PoisonError::into_inner).take();

    let Some(InputValue::Object(submitted)) = captured else {
        return Ok(validation_error_response(
            "responses",
            "The responses field is required.",
        ));
    };

    let Some(schema_fields) = form.form_content.as_array() else {
        return Ok(error_json(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Form schema is malformed.",
        ));
    };

    let mut sanitized_responses = Map::new();
    let mut files_to_upload: Vec<(String, UploadedFile)> = Vec::new();

    // Validate all text and file fields before authenticating/uploading to PocketBase...
    for field in schema_fields {
        let Some(field_id) = field.get("id").and_then(Value::as_str) else {
            continue;
        };
        let field_type = field.get("type").and_then(Value::as_str).unwrap_or("");
        let field_label = field.get("label").and_then(Value::as_str).unwrap_or(field_id);
        let is_required = field.get("required").and_then(Value::as_bool).unwrap_or(false);

        if field_type == "file" {
            let error_key = format!("responses.{field_id}");
            match submitted.get(field_id) {
                Some(InputValue::File(file)) => {
                    if let Err(reason) = validate_uploaded_file(file).await {
                        return Ok(validation_error_response(&error_key, reason));
                    }
                    files_to_upload.push((field_id.to_owned(), file.clone()));
                }
                _ => {
                    if is_required {
                        return Ok(validation_error_response(
                            &error_key,
                            format!("The {field_label} file is required."),
                        ));
                    }
                    sanitized_responses.insert(field_id.to_owned(), Value::Null);
                }
            }
        } else if let Some(val) = submitted.get(field_id) {
            if is_required && is_empty_input(val) {
                return Ok(validation_error_response(
                    &format!("responses.{field_id}"),
                    format!("The {field_label} field is required."),
                ));
            }
            sanitized_responses.insert(field_id.to_owned(), input_value_to_json(val));
        } else if is_required {
            return Ok(validation_error_response(
                &format!("responses.{field_id}"),
                format!("The {field_label} field is required."),
            ));
        }
    }

    if !files_to_upload.is_empty() {
        let Some(school) = SchoolConfig::query()
            .filter(SchoolConfig::uuid.eq(school_id))
            .first()
            .await?
        else {
            return Ok(error_json(
                StatusCode::BAD_REQUEST,
                "School context missing. Cannot upload file without valid school context.",
            ));
        };

        let pb_client = match PocketBaseClient::for_school(&school) {
            Ok(client) => client,
            Err(error) => {
                tracing::error!(%school_id, %error, "PocketBase upload configuration error");
                return Ok(error_json(
                    StatusCode::BAD_GATEWAY,
                    "File storage is not configured or unavailable for this school.",
                ));
            }
        };

        for (field_id, file) in &files_to_upload {
            match pb_client.upload_file(file, "form-submissions", "").await {
                Ok(uploaded) => {
                    sanitized_responses.insert(field_id.clone(), uploaded);
                }
                Err(error) => {
                    tracing::error!(%school_id, form_id = %form.uuid, field_id, %error, "Failed to upload form file");
                    return Ok(error_json(StatusCode::BAD_GATEWAY, "Failed to store uploaded file."));
                }
            }
        }
    }

    let form_response = create!(DynamicFormResponse {
        school_id,
        form_id: form.uuid,
        form_responses: Value::Object(sanitized_responses),
    })
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "success": true,
            "message": "Form response submitted successfully.",
            "data": {
                "uuid": form_response.uuid,
                "created_at": form_response.created_at,
            },
        })),
    )
        .into_response())
}

async fn validate_uploaded_file(file: &UploadedFile) -> Result<(), &'static str> {
    if file.size() == 0 || file.size() > MAX_FILE_SIZE_BYTES {
        return Err("The uploaded file size is invalid or exceeds 10 MB.");
    }

    let Some(client_ext) = file
        .client_extension()
        .map(str::to_ascii_lowercase)
        .filter(|ext| ALLOWED_EXTENSIONS.contains(&ext.as_str()))
    else {
        return Err("The uploaded file has an invalid or dangerous extension.");
    };

    if matches!(client_ext.as_str(), "txt" | "csv") {
        // Reject binaries or disguised executables pretending to be plain text...
        if file.extension().is_some() {
            return Err("The uploaded file has an invalid or dangerous extension.");
        }
        let Ok(bytes) = file.bytes().await else {
            return Err("The uploaded file could not be read.");
        };
        if bytes.contains(&0) || std::str::from_utf8(&bytes).is_err() {
            return Err("The uploaded text file contains invalid binary data.");
        }
        return Ok(());
    }

    let Some(detected_ext) = file.extension().map(str::to_ascii_lowercase) else {
        return Err("The uploaded file has an invalid or unrecognized format.");
    };

    let matches_allowed = match client_ext.as_str() {
        "jpg" | "jpeg" => detected_ext == "jpg",
        "docx" | "xlsx" | "pptx" => detected_ext == client_ext || detected_ext == "zip",
        "doc" | "xls" | "ppt" => detected_ext == client_ext || detected_ext == "cfb",
        other => detected_ext == other,
    };

    if !matches_allowed {
        return Err("The uploaded file has an invalid or dangerous extension.");
    }

    Ok(())
}

fn is_empty_input(value: &InputValue) -> bool {
    match value {
        InputValue::Null => true,
        InputValue::String(text) => text.trim().is_empty(),
        InputValue::Array(items) => items.is_empty(),
        InputValue::Object(map) => map.is_empty(),
        _ => false,
    }
}

fn input_value_to_json(value: &InputValue) -> Value {
    match value {
        InputValue::Null | InputValue::File(_) => Value::Null,
        InputValue::Bool(b) => Value::Bool(*b),
        InputValue::Number(n) => Value::Number(n.clone()),
        InputValue::String(s) => Value::String(s.clone()),
        InputValue::Array(items) => Value::Array(items.iter().map(input_value_to_json).collect()),
        InputValue::Object(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                out.insert(k.clone(), input_value_to_json(v));
            }
            Value::Object(out)
        }
    }
}

fn validation_error_response(key: &str, message: impl Into<String>) -> Response {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(json!({
            "success": false,
            "message": "Validation error.",
            "errors": {
                key: [message.into()],
            },
        })),
    )
        .into_response()
}
