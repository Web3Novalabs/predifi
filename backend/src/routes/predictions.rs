use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use serde_json::{json, Value};

/// Standardized error response shape returned to clients.
/// Internal details are never exposed; only a stable `code`, a safe
/// `message`, and optional structured `details` are serialized.
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: ErrorBody,
}

#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

/// Canonical error variants mapped to consistent HTTP status codes.
#[derive(Debug)]
pub enum ApiError {
    BadRequest { message: String, details: Option<Value> },
    Unauthorized { message: String },
    Forbidden { message: String },
    NotFound { message: String },
    Conflict { message: String, details: Option<Value> },
    Unprocessable { message: String, details: Option<Value> },
    Internal { context: String, source: Option<String> },
}

impl ApiError {
    pub fn bad_request(message: impl Into<String>) -> Self {
        ApiError::BadRequest { message: message.into(), details: None }
    }

    pub fn bad_request_with_details(message: impl Into<String>, details: Value) -> Self {
        ApiError::BadRequest { message: message.into(), details: Some(details) }
    }

    pub fn unauthorized(message: impl Into<String>) -> Self {
        ApiError::Unauthorized { message: message.into() }
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        ApiError::Forbidden { message: message.into() }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        ApiError::NotFound { message: message.into() }
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        ApiError::Conflict { message: message.into(), details: None }
    }

    pub fn unprocessable(message: impl Into<String>) -> Self {
        ApiError::Unprocessable { message: message.into(), details: None }
    }

    pub fn internal(context: impl Into<String>, source: impl std::fmt::Display) -> Self {
        ApiError::Internal { context: context.into(), source: Some(source.to_string()) }
    }

    pub fn internal_context(context: impl Into<String>) -> Self {
        ApiError::Internal { context: context.into(), source: None }
    }

    fn status(&self) -> StatusCode {
        match self {
            ApiError::BadRequest { .. } => StatusCode::BAD_REQUEST,
            ApiError::Unauthorized { .. } => StatusCode::UNAUTHORIZED,
            ApiError::Forbidden { .. } => StatusCode::FORBIDDEN,
            ApiError::NotFound { .. } => StatusCode::NOT_FOUND,
            ApiError::Conflict { .. } => StatusCode::CONFLICT,
            ApiError::Unprocessable { .. } => StatusCode::UNPROCESSABLE_ENTITY,
            ApiError::Internal { .. } => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn code(&self) -> &'static str {
        match self {
            ApiError::BadRequest { .. } => "BAD_REQUEST",
            ApiError::Unauthorized { .. } => "UNAUTHORIZED",
            ApiError::Forbidden { .. } => "FORBIDDEN",
            ApiError::NotFound { .. } => "NOT_FOUND",
            ApiError::Conflict { .. } => "CONFLICT",
            ApiError::Unprocessable { .. } => "UNPROCESSABLE_ENTITY",
            ApiError::Internal { .. } => "INTERNAL_SERVER_ERROR",
        }
    }

    fn client_message(&self) -> String {
        match self {
            ApiError::BadRequest { message, .. }
            | ApiError::Unauthorized { message }
            | ApiError::Forbidden { message }
            | ApiError::NotFound { message }
            | ApiError::Conflict { message, .. }
            | ApiError::Unprocessable { message, .. } => message.clone(),
            // Never leak internal error details to clients.
            ApiError::Internal { .. } => "An internal server error occurred".to_string(),
        }
    }

    fn details(&self) -> Option<Value> {
        match self {
            ApiError::BadRequest { details, .. }
            | ApiError::Conflict { details, .. }
            | ApiError::Unprocessable { details, .. } => details.clone(),
            _ => None,
        }
    }

    /// Log internal errors server-side with structured context.
    fn log_if_internal(&self) {
        if let ApiError::Internal { context, source } = self {
            match source {
                Some(src) => tracing::error!(error.context = %context, error.source = %src, "internal server error"),
                None => tracing::error!(error.context = %context, "internal server error"),
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        self.log_if_internal();
        let status = self.status();
        let body = ErrorResponse {
            error: ErrorBody {
                code: self.code().to_string(),
                message: self.client_message(),
                details: self.details(),
            },
        };
        (status, Json(body)).into_response()
    }
}

/// Convenience alias for route handler results.
pub type ApiResult<T> = Result<T, ApiError>;

/// Helper to build a structured validation error payload.
pub fn validation_details(field: &str, reason: &str) -> Value {
    json!({ "field": field, "reason": reason })
}
