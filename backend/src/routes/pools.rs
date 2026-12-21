use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::state::AppState;

/// Standardized error response shape returned to clients.
/// Internal details are never exposed; only a stable `code` and a
/// human-readable `message` (plus optional safe `details`).
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

/// Canonical error variants mapped to consistent HTTP status codes.
#[derive(Debug)]
pub enum ApiError {
    BadRequest(String),
    Unauthorized(String),
    Forbidden(String),
    NotFound(String),
    Conflict(String),
    Unprocessable(String),
    Internal(String),
}

impl ApiError {
    fn status_and_code(&self) -> (StatusCode, &'static str) {
        match self {
            ApiError::BadRequest(_) => (StatusCode::BAD_REQUEST, "BAD_REQUEST"),
            ApiError::Unauthorized(_) => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED"),
            ApiError::Forbidden(_) => (StatusCode::FORBIDDEN, "FORBIDDEN"),
            ApiError::NotFound(_) => (StatusCode::NOT_FOUND, "NOT_FOUND"),
            ApiError::Conflict(_) => (StatusCode::CONFLICT, "CONFLICT"),
            ApiError::Unprocessable(_) => (StatusCode::UNPROCESSABLE_ENTITY, "UNPROCESSABLE_ENTITY"),
            ApiError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR"),
        }
    }

    fn client_message(&self) -> String {
        match self {
            ApiError::BadRequest(m)
            | ApiError::Unauthorized(m)
            | ApiError::Forbidden(m)
            | ApiError::NotFound(m)
            | ApiError::Conflict(m)
            | ApiError::Unprocessable(m) => m.clone(),
            // Never leak internal error details to clients.
            ApiError::Internal(_) => "An internal error occurred".to_string(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code) = self.status_and_code();

        // Log internal errors server-side with structured context.
        if let ApiError::Internal(ref detail) = self {
            tracing::error!(
                error.code = code,
                error.detail = %detail,
                "internal server error"
            );
        }

        let body = ErrorResponse {
            code: code.to_string(),
            message: self.client_message(),
            details: None,
        };

        (status, Json(body)).into_response()
    }
}

/// Convert any internal/DB error into a generic 500 without leaking details.
impl From<anyhow::Error> for ApiError {
    fn from(err: anyhow::Error) -> Self {
        ApiError::Internal(err.to_string())
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        ApiError::Internal(err.to_string())
    }
}

/// GET /pools/:id — fetch a single pool by id.
pub async fn get_pool(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let pool = state
        .db
        .get_pool(&id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Pool '{id}' not found")))?;

    Ok(Json(json!(pool)))
}

/// GET /pools — list all pools.
pub async fn list_pools(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    let pools = state.db.list_pools().await?;
    Ok(Json(json!(pools)))
}

/// POST /pools — create a new pool.
pub async fn create_pool(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<Value>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let name = payload
        .get("name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| ApiError::BadRequest("Missing required field 'name'".to_string()))?;

    if name.trim().is_empty() {
        return Err(ApiError::Unprocessable(
            "Field 'name' must not be empty".to_string(),
        ));
    }

    let pool = state.db.create_pool(name).await?;
    Ok((StatusCode::CREATED, Json(json!(pool))))
}

/// DELETE /pools/:id — delete a pool by id.
pub async fn delete_pool(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let deleted = state.db.delete_pool(&id).await?;
    if !deleted {
        return Err(ApiError::NotFound(format!("Pool '{id}' not found")));
    }
    Ok(StatusCode::NO_CONTENT)
}
