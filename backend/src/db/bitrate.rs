use chrono::Utc;
use sqlx::PgPool;
use tracing::error;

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
pub struct BitrateSwitchEvent {
    pub pool_id: i64,
    pub user_address: Option<String>,
    pub from_tier: String,
    pub to_tier: String,
    pub timestamp: i64,
}

/// Insert a buffering event into the database.
///
/// These events are used for analytics and to inform adaptive bitrate decisions.
pub async fn insert_buffering_event(
    pool: &PgPool,
    event: &BufferingEvent,
) -> Result<(), sqlx::Error> {
    // The buffering_events table schema:
    // - id: serial primary key
    // - pool_id: bigint not null
    // - user_address: varchar(56) nullable
    // - is_buffering: boolean not null
    // - duration_ms: bigint nullable
    // - quality_tier: varchar(16) nullable
    // - created_at: timestamptz not null default now()
    //
    // This function inserts a single buffering event record.

    let result = sqlx::query!(
        r#"
        INSERT INTO buffering_events (
            pool_id,
            user_address,
            is_buffering,
            duration_ms,
            quality_tier,
            created_at
        )
        VALUES ($1, $2, $3, $4, $5, to_timestamp($6))
        RETURNING id
        "#,
        event.pool_id,
        event.user_address.as_deref(),
        event.is_buffering,
        event.duration_ms.map(|d| d as i64),
        event.quality_tier.as_deref(),
        event.timestamp
    )
    .execute(pool)
    .await?;

    drop(result); // Successfully inserted
    Ok(())
}

/// Insert a bitrate switch event into the database.
///
/// These events track manual and automatic quality changes.
pub async fn insert_bitrate_switch_event(
    pool: &PgPool,
    event: &BitrateSwitchEvent,
) -> Result<(), sqlx::Error> {
    let result = sqlx::query!(
        r#"
        INSERT INTO bitrate_switches (
            pool_id,
            user_address,
            from_tier,
            to_tier,
            created_at
        )
        VALUES ($1, $2, $3, $4, to_timestamp($5))
        RETURNING id
        "#,
        event.pool_id,
        event.user_address.as_deref(),
        event.from_tier,
        event.to_tier,
        event.timestamp
    )
    .execute(pool)
    .await?;

    drop(result); // Successfully inserted
    Ok(())
}

/// Get recent buffering events for a pool.
///
/// Returns events within the specified time window (in seconds).
pub async fn get_recent_buffering_events(
    pool: &PgPool,
    pool_id: i64,
    within_seconds: i64,
) -> Result<Vec<BufferingEvent>, sqlx::Error> {
    let events = sqlx::query_as!(
        BufferingEvent,
        r#"
        SELECT
            pool_id,
            user_address,
            is_buffering,
            duration_ms,
            quality_tier,
            EXTRACT(EPOCH FROM created_at)::integer AS timestamp
        FROM buffering_events
        WHERE pool_id = $1
          AND created_at >= NOW() - ($2 || ' seconds')::INTERVAL
        ORDER BY created_at DESC
        "#,
        pool_id,
        within_seconds
    )
    .fetch_all(pool)
    .await?;

    Ok(events)
}

/// Calculate buffering metrics for a pool.
///
/// Returns:
/// - recent_count: number of events in the window
/// - average_duration_ms: average buffering duration
/// - total_buffering_time_ms: total time spent buffering
pub async fn get_buffering_metrics(
    pool: &PgPool,
    pool_id: i64,
    within_seconds: i64,
) -> Result<BufferingMetrics, sqlx::Error> {
    let metrics = sqlx::query_as!(
        BufferingMetrics,
        r#"
        SELECT
            COUNT(*)::bigint AS recent_count,
            COALESCE(AVG(duration_ms), 0)::bigint AS average_duration_ms,
            COALESCE(SUM(duration_ms), 0)::bigint AS total_buffering_time_ms
        FROM buffering_events
        WHERE pool_id = $1
          AND is_buffering = true
          AND created_at >= NOW() - ($2 || ' seconds')::INTERVAL
        "#,
        pool_id,
        within_seconds
    )
    .fetch_one(pool)
    .await?;

    Ok(metrics)
}

/// Struct representing buffering metrics.
#[derive(Debug)]
pub struct BufferingMetrics {
    pub recent_count: i64,
    pub average_duration_ms: i64,
    pub total_buffering_time_ms: i64,
}

/// Get bitrate switch history for a pool.
///
/// Returns the last N switch events.
pub async fn get_bitrate_switch_history(
    pool: &PgPool,
    pool_id: i64,
    limit: i64,
) -> Result<Vec<BitrateSwitchEvent>, sqlx::Error> {
    let events = sqlx::query_as!(
        BitrateSwitchEvent,
        r#"
        SELECT
            pool_id,
            user_address,
            from_tier,
            to_tier,
            EXTRACT(EPOCH FROM created_at)::integer AS timestamp
        FROM bitrate_switches
        WHERE pool_id = $1
        ORDER BY created_at DESC
        LIMIT $2
        "#,
        pool_id,
        limit
    )
    .fetch_all(pool)
    .await?;

    Ok(events)
}

/// Get the most recent bitrate for a pool.
///
/// Returns the quality tier that was most recently selected.
pub async fn get_current_bitrate_tier(
    pool: &PgPool,
    pool_id: i64,
) -> Result<Option<String>, sqlx::Error> {
    let tier = sqlx::query_scalar!(
        r#"
        SELECT to_tier
        FROM bitrate_switches
        WHERE pool_id = $1
        ORDER BY created_at DESC
        LIMIT 1
        "#,
        pool_id
    )
    .fetch_optional(pool)
    .await?;

    Ok(tier)
}