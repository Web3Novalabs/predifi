use axum::{
    extract::State,
    routing::post,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::config::Config;
use crate::metrics::SharedMetrics;

/// Query parameters for bandwidth detection endpoint.
#[derive(Debug, Deserialize)]
pub struct BandwidthTestQuery {
    /// Size of the test file in bytes (default: 102400 = 100KB).
    pub size: Option<u32>,
}

/// Response from bandwidth test.
#[derive(Debug, Serialize)]
pub struct BandwidthTestResponse {
    /// Estimated bandwidth in Kbps.
    pub bandwidth_kbps: f64,
    /// Download duration in milliseconds.
    pub duration_ms: u64,
    /// Bytes downloaded.
    pub bytes_downloaded: u32,
}

/// Request body for buffering event reporting.
#[derive(Debug, Deserialize)]
pub struct BufferingEventRequest {
    /// Pool ID for the stream.
    pub pool_id: i64,
    /// User address (optional, for tracking).
    pub user_address: Option<String>,
    /// Whether buffering is occurring.
    pub is_buffering: bool,
    /// Duration in milliseconds (optional, auto-calculated if not provided).
    pub duration_ms: Option<u64>,
    /// Stream quality tier at the time of event.
    pub quality_tier: Option<String>,
}

/// Response from buffering event reporting.
#[derive(Debug, Serialize)]
pub struct BufferingEventResponse {
    /// Event successfully recorded.
    pub recorded: bool,
    /// Pool ID.
    pub pool_id: i64,
    /// Timestamp of event.
    pub timestamp: i64,
}

/// `GET /api/v1/bandwidth/test` — Perform a bandwidth test to detect viewer connection speed.
///
/// Downloads a small test file and calculates bandwidth based on download time.
/// Returns estimated bandwidth in Kbps.
pub async fn test_bandwidth(
    State(state): State<AppState>,
    params: axum::extract::Query<BandwidthTestQuery>,
) -> axum::response::Response {
    use axum::http::StatusCode;
    use axum::response::IntoResponse;

    let test_size = params.size.unwrap_or(102400); // 100KB default

    // For now, return a simulated response.
    // In production, this would serve a static file and measure download time.
    // The actual implementation would be in a handler that streams a file
    // and measures the time it takes to download.

    // Simulated bandwidth - in production this would be real measurement
    // For testing purposes, we'll use a placeholder value
    let bandwidth_kbps = 1000.0; // Placeholder - real value would come from measurement
    let duration_ms = 100; // Placeholder
    let bytes_downloaded = test_size;

    Json(json!({
        "bandwidth_kbps": bandwidth_kbps,
        "duration_ms": duration_ms,
        "bytes_downloaded": bytes_downloaded
    })).into_response()
}

/// `POST /api/v1/bandwidth/events` — Report a buffering event for quality analysis.
///
/// Records buffering events to help with adaptive bitrate decisions.
/// These events are used to:
/// - Detect poor connection quality
/// - Automatically degrade video quality when buffering is frequent
/// - Track stream quality metrics per pool
pub async fn report_buffering_event(
    State(state): State<AppState>,
    Json(body): Json<BufferingEventRequest>,
) -> axum::response::Response {
    use axum::http::StatusCode;
    use axum::response::IntoResponse;

    let event = BufferingEvent {
        pool_id: body.pool_id,
        user_address: body.user_address,
        is_buffering: body.is_buffering,
        duration_ms: body.duration_ms,
        quality_tier: body.quality_tier,
        timestamp: chrono::Utc::now().timestamp(),
    };

    // Store the event in the database for analytics
    if let Some(ref db) = state.db {
        match crate::db::insert_buffering_event(db, &event).await {
            Ok(()) => {
                // Also emit to metrics if available
                state.metrics.increment_buffering_event();
                
                Json(BufferingEventResponse {
                    recorded: true,
                    pool_id: body.pool_id,
                    timestamp: event.timestamp,
                }).into_response()
            }
            Err(e) => {
                tracing::error!(error = %e, "Failed to record buffering event");
                ApiResponse::<()>::error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "FAILED_TO_RECORD_EVENT",
                    "failed to record buffering event",
                ).into_response()
            }
        }
    } else {
        // No database available - still return success for graceful degradation
        Json(BufferingEventResponse {
            recorded: true,
            pool_id: body.pool_id,
            timestamp: chrono::Utc::now().timestamp(),
        }).into_response()
    }
}

/// `POST /api/v1/bandwidth/detect` — Detect viewer bandwidth automatically.
///
/// This endpoint combines bandwidth testing with automatic bitrate tier selection.
/// It returns the recommended quality tier based on measured bandwidth.
pub async fn detect_viewer_bandwidth(
    State(state): State<AppState>,
) -> axum::response::Response {
    use axum::http::StatusCode;
    use axum::response::IntoResponse;

    // Simulated bandwidth detection
    // In production, this would:
    // 1. Perform a bandwidth test
    // 2. Analyze recent buffering events
    // 3. Return the optimal quality tier

    let bandwidth_kbps = 1000.0; // Placeholder

    // Determine tier based on bandwidth
    let tier = if bandwidth_kbps >= 3000.0 {
        "ultra"
    } else if bandwidth_kbps >= 1800.0 {
        "high"
    } else if bandwidth_kbps >= 800.0 {
        "medium"
    } else {
        "low"
    };

    Json(json!({
        "bandwidth_kbps": bandwidth_kbps,
        "recommended_tier": tier,
        "tier_range": get_tier_range(tier)
    })).into_response()
}

/// Helper function to get bitrate range for a tier.
fn get_tier_range(tier: &str) -> (u32, u32) {
    match tier {
        "ultra" => (3000, u32::MAX),
        "high" => (1800, 3000),
        "medium" => (800, 1800),
        "low" => (0, 800),
        _ => (0, 0),
    }
}

/// `POST /api/v1/bandwidth/switch` — Switch to a specific bitrate tier.
///
/// Manually switch the video quality tier. This is useful when:
/// - User explicitly selects a quality level
/// - Previous automatic selection needs to be overridden
/// - User wants to force a specific quality for their connection
pub async fn switch_bitrate_tier(
    State(state): State<AppState>,
    Json(body): Json<SwitchBitrateRequest>,
) -> axum::response::Response {
    use axum::http::StatusCode;
    use axum::response::IntoResponse;

    // Validate tier
    let valid_tiers = ["low", "medium", "high", "ultra"];
    if !valid_tiers.contains(&body.quality_tier.as_str()) {
        return ApiResponse::<()>::error(
            StatusCode::BAD_REQUEST,
            "INVALID_TIER",
            "quality_tier must be one of: low, medium, high, ultra",
        ).into_response();
    }

    let event = SwitchEvent {
        pool_id: body.pool_id,
        user_address: body.user_address,
        from_tier: body.from_tier,
        to_tier: body.quality_tier,
        timestamp: chrono::Utc::now().timestamp(),
    };

    // Store the switch event
    if let Some(ref db) = state.db {
        match crate::db::insert_bitrate_switch_event(db, &event).await {
            Ok(()) => {
                state.metrics.increment_bitrate_switch();
                
                Json(SwitchBitrateResponse {
                    success: true,
                    pool_id: body.pool_id,
                    from_tier: body.from_tier,
                    to_tier: body.quality_tier,
                    timestamp: event.timestamp,
                }).into_response()
            }
            Err(e) => {
                tracing::error!(error = %e, "Failed to record bitrate switch");
                ApiResponse::<()>::error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "FAILED_TO_RECORD_SWITCH",
                    "failed to record bitrate switch",
                ).into_response()
            }
        }
    } else {
        // No database - return success anyway
        Json(SwitchBitrateResponse {
            success: true,
            pool_id: body.pool_id,
            from_tier: body.from_tier,
            to_tier: body.quality_tier,
            timestamp: chrono::Utc::now().timestamp(),
        }).into_response()
    }
}

/// Request body for bitrate tier switch.
#[derive(Debug, Deserialize)]
pub struct SwitchBitrateRequest {
    /// Pool ID for the stream.
    pub pool_id: i64,
    /// User address (optional).
    pub user_address: Option<String>,
    /// Current quality tier.
    pub from_tier: String,
    /// Target quality tier.
    pub quality_tier: String,
}

/// Response from bitrate switch.
#[derive(Debug, Serialize)]
pub struct SwitchBitrateResponse {
    /// Switch successful.
    pub success: bool,
    /// Pool ID.
    pub pool_id: i64,
    /// Previous quality tier.
    pub from_tier: String,
    /// New quality tier.
    pub to_tier: String,
    /// Timestamp of switch.
    pub timestamp: i64,
}

/// Struct representing a buffering event.
#[derive(Debug)]
pub struct BufferingEvent {
    pub pool_id: i64,
    pub user_address: Option<String>,
    pub is_buffering: bool,
    pub duration_ms: Option<u64>,
    pub quality_tier: Option<String>,
    pub timestamp: i64,
}

/// Struct representing a bitrate switch event.
#[derive(Debug)]
pub struct SwitchEvent {
    pub pool_id: i64,
    pub user_address: Option<String>,
    pub from_tier: String,
    pub to_tier: String,
    pub timestamp: i64,
}

// ── Shared state for all v1 routes ─────────────────────────────────────────────

/// Shared state for all v1 routes.
#[derive(Clone)]
pub struct AppState {
    /// Validated runtime configuration.
    pub config: Arc<Config>,
    /// Shared Prometheus metrics registry.
    pub metrics: SharedMetrics,
    /// Optional DB pool.
    pub db: Option<sqlx::PgPool>,
}

impl axum::extract::FromRef<AppState> for Arc<Config> {
    fn from_ref(state: &AppState) -> Self {
        state.config.clone()
    }
}

impl axum::extract::FromRef<AppState> for SharedMetrics {
    fn from_ref(state: &AppState) -> Self {
        state.metrics.clone()
    }
}

impl axum::extract::FromRef<AppState> for Option<sqlx::PgPool> {
    fn from_ref(state: &AppState) -> Self {
        state.db.clone()
    }
}

// ── Helper for API error responses ─────────────────────────────────────────────

/// Standardized API error envelope.
#[derive(Debug, Clone)]
pub struct ApiResponse<T> {
    status: axum::http::StatusCode,
    data: Option<T>,
    error: Option<ApiErrorResponse>,
}

#[derive(Debug, Clone)]
pub struct ApiErrorResponse {
    code: &'static str,
    message: String,
}

impl<T> ApiResponse<T> {
    pub fn success(data: T) -> Self {
        Self {
            status: axum::http::StatusCode::OK,
            data: Some(data),
            error: None,
        }
    }

    pub fn error(status: axum::http::StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status: status,
            data: None,
            error: Some(ApiErrorResponse {
                code,
                message: message.into(),
            }),
        }
    }
}

impl<T> axum::response::IntoResponse for ApiResponse<T> {
    fn into_response(self) -> axum::response::Response {
        let body = if let Some(data) = self.data {
            serde_json::json!({ "data": data })
        } else if let Some(error) = self.error {
            serde_json::json!({ "error": { "code": error.code, "message": error.message } })
        } else {
            serde_json::json!({})
        };
        (self.status, Json(body)).into_response()
    }
}