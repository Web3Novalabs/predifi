/// Chat moderation API endpoints
///
/// Provides REST endpoints for organizers to manage chat moderation in real-time

use crate::chat_moderation::{ChatModerationManager, ModerationError, ModerationAction, ModerationResult};
use axum::{
    extract::{Path, State, Json},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Shared application state including moderation manager
#[derive(Clone)]
pub struct ModerationState {
    pub moderation: ChatModerationManager,
}

/// Ban user request payload
#[derive(Debug, Deserialize)]
pub struct BanUserRequest {
    pub user_address: String,
    pub reason: String,
    pub duration_minutes: Option<u32>,
}

/// Unban user request payload
#[derive(Debug, Deserialize)]
pub struct UnbanUserRequest {
    pub user_address: String,
}

/// Mute user request payload
#[derive(Debug, Deserialize)]
pub struct MuteUserRequest {
    pub user_address: String,
    pub duration_minutes: Option<u32>,
}

/// Unmute user request payload
#[derive(Debug, Deserialize)]
pub struct UnmuteUserRequest {
    pub user_address: String,
}

/// Slow mode request payload
#[derive(Debug, Deserialize)]
pub struct SlowModeRequest {
    pub enabled: bool,
    pub seconds_between_messages: u32,
}

/// Word filter request payload
#[derive(Debug, Deserialize)]
pub struct AddWordFilterRequest {
    pub pattern: String,
    pub replacement: String,
    pub case_sensitive: bool,
}

/// Remove word filter request payload
#[derive(Debug, Deserialize)]
pub struct RemoveWordFilterRequest {
    pub filter_id: String,
}

/// Moderate message request payload
#[derive(Debug, Deserialize)]
pub struct ModerateMessageRequest {
    pub user_address: String,
    pub message: String,
}

/// Success response wrapper
#[derive(Debug, Serialize)]
pub struct SuccessResponse<T: Serialize> {
    pub success: bool,
    pub data: T,
}

/// Error response wrapper
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub success: bool,
    pub error: String,
    pub code: String,
}

/// Convert ModerationError to response
fn moderation_error_to_response(error: ModerationError) -> Response {
    match error {
        ModerationError::UserNotFound => {
            (StatusCode::NOT_FOUND, Json(ErrorResponse {
                success: false,
                error: "User not found".to_string(),
                code: "USER_NOT_FOUND".to_string(),
            }))
        }
        ModerationError::PoolNotFound => {
            (StatusCode::NOT_FOUND, Json(ErrorResponse {
                success: false,
                error: "Pool not found".to_string(),
                code: "POOL_NOT_FOUND".to_string(),
            }))
        }
        ModerationError::InvalidAction => {
            (StatusCode::BAD_REQUEST, Json(ErrorResponse {
                success: false,
                error: "Invalid action".to_string(),
                code: "INVALID_ACTION".to_string(),
            }))
        }
        ModerationError::AlreadyBanned => {
            (StatusCode::CONFLICT, Json(ErrorResponse {
                success: false,
                error: "User is already banned".to_string(),
                code: "ALREADY_BANNED".to_string(),
            }))
        }
        ModerationError::NotBanned => {
            (StatusCode::NOT_FOUND, Json(ErrorResponse {
                success: false,
                error: "User is not banned".to_string(),
                code: "NOT_BANNED".to_string(),
            }))
        }
        ModerationError::InvalidWordFilter => {
            (StatusCode::BAD_REQUEST, Json(ErrorResponse {
                success: false,
                error: "Invalid word filter".to_string(),
                code: "INVALID_WORD_FILTER".to_string(),
            }))
        }
    }
    .into_response()
}

/// Ban a user from chat
/// 
/// POST /api/v1/pools/{pool_id}/moderation/ban
pub async fn ban_chat_user(
    Path(pool_id): Path<u64>,
    State(state): State<ModerationState>,
    Json(payload): Json<BanUserRequest>,
) -> impl IntoResponse {
    let result = state.moderation.ban_chat_user(
        pool_id,
        &payload.user_address,
        &payload.reason,
        "organizer", // In real implementation, extract from JWT
        payload.duration_minutes,
    ).await;

    match result {
        Ok(()) => (
            StatusCode::OK,
            Json(SuccessResponse {
                success: true,
                data: json!({
                    "user_address": payload.user_address,
                    "pool_id": pool_id,
                    "banned_at": chrono::Utc::now().to_rfc3339(),
                    "duration_minutes": payload.duration_minutes,
                }),
            }),
        ).into_response(),
        Err(e) => moderation_error_to_response(e),
    }
}

/// Unban a user from chat
/// 
/// DELETE /api/v1/pools/{pool_id}/moderation/ban/{user_address}
pub async fn unban_chat_user(
    Path((pool_id, user_address)): Path<(u64, String)>,
    State(state): State<ModerationState>,
) -> impl IntoResponse {
    let result = state.moderation.unban_chat_user(pool_id, &user_address, "organizer").await;

    match result {
        Ok(()) => (
            StatusCode::OK,
            Json(SuccessResponse {
                success: true,
                data: json!({
                    "user_address": user_address,
                    "pool_id": pool_id,
                    "unbanned_at": chrono::Utc::now().to_rfc3339(),
                }),
            }),
        ).into_response(),
        Err(e) => moderation_error_to_response(e),
    }
}

/// Get banned users for a pool
/// 
/// GET /api/v1/pools/{pool_id}/moderation/banned-users
pub async fn get_banned_users(
    Path(pool_id): Path<u64>,
    State(state): State<ModerationState>,
) -> impl IntoResponse {
    let banned = state.moderation.get_banned_users(pool_id).await;
    
    (
        StatusCode::OK,
        Json(SuccessResponse {
            success: true,
            data: json!({
                "pool_id": pool_id,
                "banned_users": banned,
                "count": banned.len(),
            }),
        }),
    )
}

/// Mute a user
/// 
/// POST /api/v1/pools/{pool_id}/moderation/mute
pub async fn mute_user(
    Path(pool_id): Path<u64>,
    State(state): State<ModerationState>,
    Json(payload): Json<MuteUserRequest>,
) -> impl IntoResponse {
    let result = state.moderation.mute_user(
        pool_id,
        &payload.user_address,
        "organizer",
        payload.duration_minutes,
    ).await;

    match result {
        Ok(()) => (
            StatusCode::OK,
            Json(SuccessResponse {
                success: true,
                data: json!({
                    "user_address": payload.user_address,
                    "pool_id": pool_id,
                    "muted_at": chrono::Utc::now().to_rfc3339(),
                    "duration_minutes": payload.duration_minutes,
                }),
            }),
        ).into_response(),
        Err(e) => moderation_error_to_response(e),
    }
}

/// Unmute a user
/// 
/// DELETE /api/v1/pools/{pool_id}/moderation/mute/{user_address}
pub async fn unmute_user(
    Path((pool_id, user_address)): Path<(u64, String)>,
    State(state): State<ModerationState>,
) -> impl IntoResponse {
    let result = state.moderation.unmute_user(pool_id, &user_address, "organizer").await;

    match result {
        Ok(()) => (
            StatusCode::OK,
            Json(SuccessResponse {
                success: true,
                data: json!({
                    "user_address": user_address,
                    "pool_id": pool_id,
                    "unmuted_at": chrono::Utc::now().to_rfc3339(),
                }),
            }),
        ).into_response(),
        Err(e) => moderation_error_to_response(e),
    }
}

/// Get muted users for a pool
/// 
/// GET /api/v1/pools/{pool_id}/moderation/muted-users
pub async fn get_muted_users(
    Path(pool_id): Path<u64>,
    State(state): State<ModerationState>,
) -> impl IntoResponse {
    let muted = state.moderation.get_muted_users(pool_id).await;
    
    (
        StatusCode::OK,
        Json(SuccessResponse {
            success: true,
            data: json!({
                "pool_id": pool_id,
                "muted_users": muted,
                "count": muted.len(),
            }),
        }),
    )
}

/// Set slow mode for a pool
/// 
/// POST /api/v1/pools/{pool_id}/moderation/slow-mode
pub async fn set_slow_mode(
    Path(pool_id): Path<u64>,
    State(state): State<ModerationState>,
    Json(payload): Json<SlowModeRequest>,
) -> impl IntoResponse {
    let result = state.moderation.set_slow_mode(
        pool_id,
        payload.enabled,
        payload.seconds_between_messages,
        "organizer",
    ).await;

    match result {
        Ok(()) => (
            StatusCode::OK,
            Json(SuccessResponse {
                success: true,
                data: json!({
                    "pool_id": pool_id,
                    "enabled": payload.enabled,
                    "seconds_between_messages": payload.seconds_between_messages,
                    "configured_at": chrono::Utc::now().to_rfc3339(),
                }),
            }),
        ).into_response(),
        Err(e) => moderation_error_to_response(e),
    }
}

/// Get slow mode configuration
/// 
/// GET /api/v1/pools/{pool_id}/moderation/slow-mode
pub async fn get_slow_mode(
    Path(pool_id): Path<u64>,
    State(state): State<ModerationState>,
) -> impl IntoResponse {
    let slow_mode = state.moderation.get_slow_mode(pool_id).await;
    
    (
        StatusCode::OK,
        Json(SuccessResponse {
            success: true,
            data: json!({
                "pool_id": pool_id,
                "slow_mode": slow_mode,
            }),
        }),
    )
}

/// Add a word filter
/// 
/// POST /api/v1/pools/{pool_id}/moderation/word-filters
pub async fn add_word_filter(
    Path(pool_id): Path<u64>,
    State(state): State<ModerationState>,
    Json(payload): Json<AddWordFilterRequest>,
) -> impl IntoResponse {
    let result = state.moderation.add_word_filter(
        pool_id,
        &payload.pattern,
        &payload.replacement,
        payload.case_sensitive,
        "organizer",
    ).await;

    match result {
        Ok(filter_id) => (
            StatusCode::CREATED,
            Json(SuccessResponse {
                success: true,
                data: json!({
                    "filter_id": filter_id,
                    "pool_id": pool_id,
                    "pattern": payload.pattern,
                    "replacement": payload.replacement,
                    "case_sensitive": payload.case_sensitive,
                    "created_at": chrono::Utc::now().to_rfc3339(),
                }),
            }),
        ).into_response(),
        Err(e) => moderation_error_to_response(e),
    }
}

/// Get word filters for a pool
/// 
/// GET /api/v1/pools/{pool_id}/moderation/word-filters
pub async fn get_word_filters(
    Path(pool_id): Path<u64>,
    State(state): State<ModerationState>,
) -> impl IntoResponse {
    let filters = state.moderation.get_word_filters(pool_id).await;
    
    (
        StatusCode::OK,
        Json(SuccessResponse {
            success: true,
            data: json!({
                "pool_id": pool_id,
                "filters": filters,
                "count": filters.len(),
            }),
        }),
    )
}

/// Remove a word filter
/// 
/// DELETE /api/v1/pools/{pool_id}/moderation/word-filters/{filter_id}
pub async fn remove_word_filter(
    Path((pool_id, filter_id)): Path<(u64, String)>,
    State(state): State<ModerationState>,
) -> impl IntoResponse {
    let result = state.moderation.remove_word_filter(pool_id, &filter_id, "organizer").await;

    match result {
        Ok(()) => (
            StatusCode::OK,
            Json(SuccessResponse {
                success: true,
                data: json!({
                    "filter_id": filter_id,
                    "pool_id": pool_id,
                    "removed_at": chrono::Utc::now().to_rfc3339(),
                }),
            }),
        ).into_response(),
        Err(e) => moderation_error_to_response(e),
    }
}

/// Moderate a chat message
/// 
/// POST /api/v1/pools/{pool_id}/moderation/moderate-message
pub async fn moderate_chat_message(
    Path(pool_id): Path<u64>,
    State(state): State<ModerationState>,
    Json(payload): Json<ModerateMessageRequest>,
) -> impl IntoResponse {
    let result = state.moderation.moderate_chat_message(
        pool_id,
        &payload.user_address,
        &payload.message,
    ).await;

    match result {
        Ok(moderation) => (
            StatusCode::OK,
            Json(SuccessResponse {
                success: true,
                data: json!({
                    "allowed": moderation.allowed,
                    "moderated_text": moderation.moderated_text,
                    "filtered_words": moderation.filtered_words,
                    "reason": moderation.reason,
                    "user_address": payload.user_address,
                    "pool_id": pool_id,
                }),
            }),
        ).into_response(),
        Err(e) => moderation_error_to_response(e),
    }
}

/// Get moderation logs for a pool
/// 
/// GET /api/v1/pools/{pool_id}/moderation/logs?limit=100
pub async fn get_moderation_logs(
    Path(pool_id): Path<u64>,
    State(state): State<ModerationState>,
) -> impl IntoResponse {
    let limit = 100;
    let logs = state.moderation.get_moderation_logs(pool_id, limit).await;
    
    (
        StatusCode::OK,
        Json(SuccessResponse {
            success: true,
            data: json!({
                "pool_id": pool_id,
                "logs": logs,
                "count": logs.len(),
            }),
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_success_response_serialization() {
        let response = SuccessResponse {
            success: true,
            data: json!({"test": "data"}),
        };
        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("\"success\":true"));
    }

    #[test]
    fn test_error_response_serialization() {
        let response = ErrorResponse {
            success: false,
            error: "Test error".to_string(),
            code: "TEST_ERROR".to_string(),
        };
        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("\"success\":false"));
        assert!(json.contains("\"code\":\"TEST_ERROR\""));
    }
}
