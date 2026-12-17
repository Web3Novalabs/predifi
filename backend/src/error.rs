use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use serde_json::{json, Value};

/// Standardized error response body returned to clients.
///
/// `code` is a stable, machine-readable identifier, `message` is a safe
/// human-readable description, and `details` carries optional structured
/// context (e.g. field-level validation errors). Internal error details are
/// never included here.
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

/// Common error type usable across all route handlers in `routes/`.
#[derive(Debug)]
pub enum ApiError {
    /// 400 Bad Request
    BadRequest { message: String, details: Option<Value> },
    /// 401 Unauthorized
    Unauthorized { message: String },
    /// 403 Forbidden
    Forbidden { message: String },
    /// 404 Not Found
    NotFound { message: String },
    /// 409 Conflict
    Conflict { message: String, details: Option<Value> },
    /// 422 Unprocessable Entity
    Unprocessable { message: String, details: Option<Value> },
    /// 500 Internal Server Error. Internal details are logged, never returned.
    Internal { message: String, source: Option<String> },
}

impl ApiError {
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::BadRequest { message: message.into(), details: None }
    }

    pub fn bad_request_with_details(message: impl Into<String>, details: Value) -> Self {
        Self::BadRequest { message: message.into(), details: Some(details) }
    }

    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::Unauthorized { message: message.into() }
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::Forbidden { message: message.into() }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound { message: message.into() }
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::Conflict { message: message.into(), details: None }
    }

    pub fn unprocessable(message: impl Into<String>) -> Self {
        Self::Unprocessable { message: message.into(), details: None }
    }

    pub fn unprocessable_with_details(message: impl Into<String>, details: Value) -> Self {
        Self::Unprocessable { message: message.into(), details: Some(details) }
    }

    /// Construct an internal error. The `source` is logged server-side only.
    pub fn internal(message: impl Into<String>, source: impl Into<String>) -> Self {
        Self::Internal { message: message.into(), source: Some(source.into()) }
    }

    pub fn status(&self) -> StatusCode {
        match self {
            Self::BadRequest { .. } => StatusCode::BAD_REQUEST,
            Self::Unauthorized { .. } => StatusCode::UNAUTHORIZED,
            Self::Forbidden { .. } => StatusCode::FORBIDDEN,
            Self::NotFound { .. } => StatusCode::NOT_FOUND,
            Self::Conflict { .. } => StatusCode::CONFLICT,
            Self::Unprocessable { .. } => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Internal { .. } => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn code(&self) -> &'static str {
        match self {
            Self::BadRequest { .. } => "BAD_REQUEST",
            Self::Unauthorized { .. } => "UNAUTHORIZED",
            Self::Forbidden { .. } => "FORBIDDEN",
            Self::NotFound { .. } => "NOT_FOUND",
            Self::Conflict { .. } => "CONFLICT",
            Self::Unprocessable { .. } => "UNPROCESSABLE_ENTITY",
            Self::Internal { .. } => "INTERNAL_SERVER_ERROR",
        }
    }

    fn client_message(&self) -> String {
        match self {
            Self::BadRequest { message, .. }
            | Self::Unauthorized { message }
            | Self::Forbidden { message }
            | Self::NotFound { message }
            | Self::Conflict { message, .. }
            | Self::Unprocessable { message, .. } => message.clone(),
            // Never leak internal error details to clients.
            Self::Internal { .. } => "An internal server error occurred".to_string(),
        }
    }

    fn details(&self) -> Option<Value> {
        match self {
            Self::BadRequest { details, .. }
            | Self::Conflict { details, .. }
            | Self::Unprocessable { details, .. } => details.clone(),
            _ => None,
        }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code(), self.client_message())
    }
}

impl std::error::Error for ApiError {}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status();

        // Log internal errors server-side with structured context.
        if let Self::Internal { message, source } = &self {
            tracing::error!(
                status = status.as_u16(),
                code = self.code(),
                message = %message,
                source = source.as_deref().unwrap_or("unknown"),
                "internal server error"
            );
        }

        let body = ErrorResponse {
            code: self.code().to_string(),
            message: self.client_message(),
            details: self.details(),
        };

        (status, Json(body)).into_response()
    }
}

/// Convenience conversion for common error types so handlers can use `?`.
impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        match err {
            sqlx::Error::RowNotFound => ApiError::not_found("Resource not found"),
            other => ApiError::internal("Database error", other.to_string()),
        }
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(err: serde_json::Error) -> Self {
        ApiError::bad_request_with_details(
            "Invalid request payload",
            json!({ "reason": err.to_string() }),
        )
    }
}

/// Result alias for route handlers.
pub type ApiResult<T> = Result<T, ApiError>;
