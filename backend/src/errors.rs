//! Application error type + HTTP mapping.
//!
//! One small enum, `AppError`, covers every failure a handler can report.
//! Axum turns it into the standard JSON error envelope defined in
//! docs/SYSTEM_ARCHITECTURE.md §4:
//!
//!   { "error": { "code": "VALIDATION_ERROR", "message": "...",
//!                "details": [ {"field": "...", "reason": "..."} ] } }
//!
//! Handlers just `return Err(AppError::...)` (or `?` on sqlx errors);
//! Axum does the rest through `IntoResponse`.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

/// A field-level validation problem, sent to the client in `details[]`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FieldError {
    pub field: String,
    pub reason: String,
}

#[derive(Debug)]
pub enum AppError {
    /// 422 — one or more input fields failed validation.
    Validation(Vec<FieldError>),

    /// 404 — the requested row does not exist.
    NotFound(&'static str),

    /// 409 — state conflict (duplicate task number, illegal status
    /// transition, project still has tasks, ...).
    Conflict { code: &'static str, message: String },

    /// 413 — uploaded file exceeds the 25 MB limit (SRS A-07).
    FileTooLarge,

    /// 415 — upload type not in the allow list (SRS FR-007).
    UnsupportedFileType { extension: String },

    /// 404 — attachment row exists but the file is gone from disk
    /// (API-019: code `STORAGE_ERROR`, the row is kept).
    FileMissing,

    /// 500 — database problem (constraint, io, ...).
    Database(String),

    /// 500 — filesystem/storage problem (API-018/020: code
    /// `STORAGE_ERROR`).
    Storage(String),

    /// 400 — malformed query parameters (API-022…024: bad `from`/`to`
    /// dates, `from > to`, or a span over 370 days).
    BadRequest(String),

    /// 500 — a report could not be rendered or written (API-022…024:
    /// code `EXPORT_FAILED`).
    ExportFailed(String),

    /// 500 — anything unexpected.
    Internal(String),
}

/// sqlx errors surface as `Database` — the message is good enough for a
/// local app, and the structured `code` tells the frontend *what kind*.
impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        AppError::Database(error.to_string())
    }
}

/// Convert an `AppError` into an actual HTTP response.
///
/// `match` on the variant, build the JSON body, return the status code.
/// This is the ONLY place that knows the JSON error shape — handlers stay
/// clean and just return `Err(AppError::...)`.
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code, message, details) = match &self {
            AppError::Validation(fields) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "VALIDATION_ERROR",
                "One or more fields are invalid".to_string(),
                fields.clone(),
            ),
            AppError::NotFound(entity) => (
                StatusCode::NOT_FOUND,
                "NOT_FOUND",
                format!("{entity} not found"),
                Vec::new(),
            ),
            AppError::Conflict { code, message } => {
                (StatusCode::CONFLICT, *code, message.clone(), Vec::new())
            }
            AppError::FileTooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "FILE_TOO_LARGE",
                "file exceeds the size limit".to_string(),
                Vec::new(),
            ),
            AppError::UnsupportedFileType { extension } => (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "UNSUPPORTED_TYPE",
                format!("file type \"{extension}\" is not allowed"),
                Vec::new(),
            ),
            AppError::FileMissing => (
                StatusCode::NOT_FOUND,
                "STORAGE_ERROR",
                "file is missing on disk".to_string(),
                Vec::new(),
            ),
            AppError::Database(msg) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "DATABASE_ERROR",
                msg.clone(),
                Vec::new(),
            ),
            AppError::Storage(msg) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "STORAGE_ERROR",
                msg.clone(),
                Vec::new(),
            ),
            AppError::BadRequest(msg) => (
                StatusCode::BAD_REQUEST,
                "BAD_REQUEST",
                msg.clone(),
                Vec::new(),
            ),
            AppError::ExportFailed(msg) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "EXPORT_FAILED",
                msg.clone(),
                Vec::new(),
            ),
            AppError::Internal(msg) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL",
                msg.clone(),
                Vec::new(),
            ),
        };

        let body = Json(json!({
            "error": {
                "code": code,
                "message": message,
                "details": details,
            }
        }));
        (status, body).into_response()
    }
}
