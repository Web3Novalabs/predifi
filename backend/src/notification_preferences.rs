//! Push notification preferences, quiet hours enforcement, and channel routing (Issue #2298).
//!
//! Lets users configure delivery preferences across four channels (`push`,
//! `email`, `sms`, `in_app`) globally and per event category, together with
//! timezone-aware quiet hours (supporting both daytime and midnight-wrapping
//! windows plus an urgent-alert bypass).
//!
//! Core entry points:
//! * [`save_notification_preferences`] — validate and persist a user's
//!   notification preferences in PostgreSQL.
//! * [`enforce_quiet_hours`] — evaluate whether quiet hours are active at a
//!   given timestamp and split channels into immediate vs. deferred delivery.
//! * [`route_notification`] — resolve the final delivery plan for an event
//!   payload across global settings, category overrides, and quiet hours.

use std::collections::BTreeMap;
use std::fmt;

use chrono::{DateTime, Duration, FixedOffset, Timelike, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tracing::{debug, instrument};

/// Maximum number of per-category overrides stored per user.
pub const MAX_CATEGORY_OVERRIDES: usize = 64;

/// Maximum length of an event category identifier.
pub const MAX_CATEGORY_NAME_LEN: usize = 64;

/// Minimum allowed UTC offset in minutes (`UTC-12:00`).
pub const MIN_TZ_OFFSET_MINUTES: i16 = -720;

/// Maximum allowed UTC offset in minutes (`UTC+14:00`).
pub const MAX_TZ_OFFSET_MINUTES: i16 = 840;

/// Supported notification delivery channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationChannel {
    Push,
    Email,
    Sms,
    InApp,
}

impl NotificationChannel {
    /// All supported channels in canonical routing order.
    pub const ALL: [NotificationChannel; 4] = [
        NotificationChannel::Push,
        NotificationChannel::Email,
        NotificationChannel::Sms,
        NotificationChannel::InApp,
    ];

    /// Whether this channel is considered intrusive (subject to quiet hours
    /// suppression). `InApp` notifications remain available in the user's
    /// inbox silently during quiet hours.
    pub fn is_intrusive(self) -> bool {
        !matches!(self, NotificationChannel::InApp)
    }

    /// Canonical lowercase name used in storage and delivery logs.
    pub fn as_str(self) -> &'static str {
        match self {
            NotificationChannel::Push => "push",
            NotificationChannel::Email => "email",
            NotificationChannel::Sms => "sms",
            NotificationChannel::InApp => "in_app",
        }
    }
}

/// Enable/disable switches for each supported delivery channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelPreferences {
    #[serde(default = "default_true")]
    pub push: bool,
    #[serde(default = "default_true")]
    pub email: bool,
    #[serde(default)]
    pub sms: bool,
    #[serde(default = "default_true")]
    pub in_app: bool,
}

fn default_true() -> bool {
    true
}

impl Default for ChannelPreferences {
    fn default() -> Self {
        Self {
            push: true,
            email: true,
            sms: false,
            in_app: true,
        }
    }
}

impl ChannelPreferences {
    /// Check whether a specific channel is enabled.
    pub fn is_enabled(&self, channel: NotificationChannel) -> bool {
        match channel {
            NotificationChannel::Push => self.push,
            NotificationChannel::Email => self.email,
            NotificationChannel::Sms => self.sms,
            NotificationChannel::InApp => self.in_app,
        }
    }

    /// Return every channel enabled in this preference set.
    pub fn enabled_channels(&self) -> Vec<NotificationChannel> {
        NotificationChannel::ALL
            .into_iter()
            .filter(|&ch| self.is_enabled(ch))
            .collect()
    }
}

/// Timezone-aware quiet hours configuration.
///
/// Supports both same-day windows (e.g., `13:00`–`15:00`) and overnight
/// windows that cross midnight (e.g., `22:00`–`07:00`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietHours {
    /// Master switch for quiet hours enforcement.
    #[serde(default)]
    pub enabled: bool,
    /// Start hour in user's local 24-hour clock (`0..=23`).
    #[serde(default = "default_quiet_start_hour")]
    pub start_hour: u8,
    /// Start minute (`0..=59`).
    #[serde(default)]
    pub start_minute: u8,
    /// End hour in user's local 24-hour clock (`0..=23`).
    #[serde(default = "default_quiet_end_hour")]
    pub end_hour: u8,
    /// End minute (`0..=59`).
    #[serde(default)]
    pub end_minute: u8,
    /// Fixed UTC offset in minutes (`-720..=840`, e.g. `-300` for UTC-5).
    #[serde(default)]
    pub timezone_offset_minutes: i16,
    /// When true, urgent notifications (such as event cancellations or
    /// security alerts) bypass quiet hours.
    #[serde(default = "default_true")]
    pub allow_urgent: bool,
}

fn default_quiet_start_hour() -> u8 {
    22
}

fn default_quiet_end_hour() -> u8 {
    7
}

impl Default for QuietHours {
    fn default() -> Self {
        Self {
            enabled: false,
            start_hour: default_quiet_start_hour(),
            start_minute: 0,
            end_hour: default_quiet_end_hour(),
            end_minute: 0,
            timezone_offset_minutes: 0,
            allow_urgent: true,
        }
    }
}

impl QuietHours {
    /// Validate clock and timezone bounds.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.start_hour >= 24 || self.end_hour >= 24 {
            return Err("quiet hours start_hour and end_hour must be in 0..=23");
        }
        if self.start_minute >= 60 || self.end_minute >= 60 {
            return Err("quiet hours start_minute and end_minute must be in 0..=59");
        }
        if !(MIN_TZ_OFFSET_MINUTES..=MAX_TZ_OFFSET_MINUTES).contains(&self.timezone_offset_minutes)
        {
            return Err("timezone_offset_minutes must be between -720 and 840");
        }
        Ok(())
    }

    fn start_total_minutes(&self) -> u32 {
        u32::from(self.start_hour) * 60 + u32::from(self.start_minute)
    }

    fn end_total_minutes(&self) -> u32 {
        u32::from(self.end_hour) * 60 + u32::from(self.end_minute)
    }
}

/// Complete notification preference profile for a single user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationPreferences {
    /// Wallet address / user identifier.
    pub user_address: String,
    /// Global master settings per channel.
    #[serde(default)]
    pub channels: ChannelPreferences,
    /// Per-event-category channel overrides (keys normalized to lowercase).
    #[serde(default)]
    pub categories: BTreeMap<String, ChannelPreferences>,
    /// Quiet hours schedule.
    #[serde(default)]
    pub quiet_hours: QuietHours,
    /// Timestamp of the last preference update.
    #[serde(default = "Utc::now")]
    pub updated_at: DateTime<Utc>,
}

impl NotificationPreferences {
    /// Construct default notification preferences for `user_address`.
    pub fn default_for(user_address: impl Into<String>) -> Self {
        Self {
            user_address: user_address.into(),
            channels: ChannelPreferences::default(),
            categories: BTreeMap::new(),
            quiet_hours: QuietHours::default(),
            updated_at: Utc::now(),
        }
    }

    /// Validate and normalize this preference record, returning a clean copy.
    pub fn validated(&self, user_address: &str) -> Result<Self, NotificationPreferencesError> {
        let addr = user_address.trim();
        if addr.is_empty() {
            return Err(NotificationPreferencesError::Validation(
                "user_address must not be empty".to_string(),
            ));
        }

        self.quiet_hours
            .validate()
            .map_err(|msg| NotificationPreferencesError::Validation(msg.to_string()))?;

        if self.categories.len() > MAX_CATEGORY_OVERRIDES {
            return Err(NotificationPreferencesError::Validation(format!(
                "at most {MAX_CATEGORY_OVERRIDES} category overrides are allowed"
            )));
        }

        let mut normalized_categories = BTreeMap::new();
        for (raw_category, ch_prefs) in &self.categories {
            let category = normalize_category(raw_category)?;
            normalized_categories.insert(category, *ch_prefs);
        }

        Ok(Self {
            user_address: addr.to_string(),
            channels: self.channels,
            categories: normalized_categories,
            quiet_hours: self.quiet_hours,
            updated_at: Utc::now(),
        })
    }
}

/// HTTP request body for `PUT /api/v1/users/:address/notification-preferences`.
#[derive(Debug, Clone, Deserialize)]
pub struct SaveNotificationPreferencesRequest {
    #[serde(default)]
    pub channels: ChannelPreferences,
    #[serde(default)]
    pub categories: BTreeMap<String, ChannelPreferences>,
    #[serde(default)]
    pub quiet_hours: QuietHours,
}

impl SaveNotificationPreferencesRequest {
    /// Convert an incoming request into a [`NotificationPreferences`] struct.
    pub fn into_preferences(self, user_address: impl Into<String>) -> NotificationPreferences {
        NotificationPreferences {
            user_address: user_address.into(),
            channels: self.channels,
            categories: self.categories,
            quiet_hours: self.quiet_hours,
            updated_at: Utc::now(),
        }
    }
}

/// Event notification payload to route across channels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationPayload {
    pub user_address: String,
    /// Event category (e.g., `pool_resolved`, `pool_ending_soon`,
    /// `event_canceled`, `ticket_update`, `marketing`).
    pub category: String,
    pub title: String,
    pub message: String,
    /// Urgent notifications bypass quiet hours when `quiet_hours.allow_urgent`
    /// is enabled.
    #[serde(default)]
    pub urgent: bool,
    #[serde(default = "Utc::now")]
    pub created_at: DateTime<Utc>,
}

/// Output of [`enforce_quiet_hours`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietHoursDecision {
    /// True when at least one channel was deferred by active quiet hours.
    pub suppressed: bool,
    /// Channels permitted to deliver immediately.
    pub active_channels: Vec<NotificationChannel>,
    /// Channels deferred until quiet hours end.
    pub suppressed_channels: Vec<NotificationChannel>,
    /// UTC timestamp when deferred channels may be delivered, if any.
    pub defer_until: Option<DateTime<Utc>>,
}

/// Output of [`route_notification`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutingDecision {
    pub user_address: String,
    pub category: String,
    /// Channels to dispatch immediately.
    pub deliver_channels: Vec<NotificationChannel>,
    /// Channels to enqueue for deferred dispatch after quiet hours end.
    pub deferred_channels: Vec<NotificationChannel>,
    /// True if quiet hours deferred one or more channels.
    pub suppressed_by_quiet_hours: bool,
    /// UTC timestamp when deferred channels should be delivered.
    pub defer_until: Option<DateTime<Utc>>,
}

/// Errors produced when validating or persisting notification preferences.
#[derive(Debug)]
pub enum NotificationPreferencesError {
    Validation(String),
    Database(sqlx::Error),
    Serialization(serde_json::Error),
}

impl fmt::Display for NotificationPreferencesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NotificationPreferencesError::Validation(msg) => {
                write!(f, "invalid preferences: {msg}")
            }
            NotificationPreferencesError::Database(err) => write!(f, "database error: {err}"),
            NotificationPreferencesError::Serialization(err) => {
                write!(f, "serialization error: {err}")
            }
        }
    }
}

impl std::error::Error for NotificationPreferencesError {}

impl From<sqlx::Error> for NotificationPreferencesError {
    fn from(err: sqlx::Error) -> Self {
        NotificationPreferencesError::Database(err)
    }
}

impl From<serde_json::Error> for NotificationPreferencesError {
    fn from(err: serde_json::Error) -> Self {
        NotificationPreferencesError::Serialization(err)
    }
}

/// Normalize and validate an event category key.
fn normalize_category(raw: &str) -> Result<String, NotificationPreferencesError> {
    let trimmed = raw.trim().to_lowercase();
    if trimmed.is_empty() {
        return Err(NotificationPreferencesError::Validation(
            "event category name must not be empty".to_string(),
        ));
    }
    if trimmed.len() > MAX_CATEGORY_NAME_LEN {
        return Err(NotificationPreferencesError::Validation(format!(
            "event category name must be {MAX_CATEGORY_NAME_LEN} characters or fewer"
        )));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err(NotificationPreferencesError::Validation(
            "event category name may only contain ASCII letters, digits, '_', '-', or '.'"
                .to_string(),
        ));
    }
    Ok(trimmed)
}

/// Validate and persist notification preferences for `user_address` in
/// PostgreSQL.
///
/// Upserts into `user_notification_preferences` and returns the normalized
/// preference record that was stored.
#[instrument(skip(pool, prefs), name = "notifications.save_preferences")]
pub async fn save_notification_preferences(
    pool: &PgPool,
    user_address: &str,
    prefs: &NotificationPreferences,
) -> Result<NotificationPreferences, NotificationPreferencesError> {
    let normalized = prefs.validated(user_address)?;
    let serialized = serde_json::to_value(&normalized)?;

    sqlx::query(
        r#"
        INSERT INTO user_notification_preferences (user_address, preferences, updated_at)
        VALUES ($1, $2, $3)
        ON CONFLICT (user_address) DO UPDATE
           SET preferences = EXCLUDED.preferences,
               updated_at  = EXCLUDED.updated_at
        "#,
    )
    .bind(&normalized.user_address)
    .bind(serialized)
    .bind(normalized.updated_at)
    .execute(pool)
    .await?;

    debug!(
        user = %normalized.user_address,
        categories = normalized.categories.len(),
        quiet_hours_enabled = normalized.quiet_hours.enabled,
        "saved notification preferences"
    );

    Ok(normalized)
}

/// Load a user's stored notification preferences, falling back to
/// [`NotificationPreferences::default_for`] if none have been saved yet.
#[instrument(skip(pool), name = "notifications.load_preferences")]
pub async fn load_notification_preferences(
    pool: &PgPool,
    user_address: &str,
) -> Result<NotificationPreferences, NotificationPreferencesError> {
    let addr = user_address.trim();
    if addr.is_empty() {
        return Err(NotificationPreferencesError::Validation(
            "user_address must not be empty".to_string(),
        ));
    }

    let row: Option<(serde_json::Value,)> = sqlx::query_as(
        "SELECT preferences FROM user_notification_preferences WHERE user_address = $1",
    )
    .bind(addr)
    .fetch_optional(pool)
    .await?;

    match row {
        Some((json,)) => {
            let mut prefs: NotificationPreferences = serde_json::from_value(json)?;
            prefs.user_address = addr.to_string();
            Ok(prefs)
        }
        None => Ok(NotificationPreferences::default_for(addr)),
    }
}

/// Evaluate quiet hours against a candidate set of delivery channels at `now`.
///
/// * If quiet hours are disabled or `now` falls outside the configured local
///   window, all candidate channels are returned as `active_channels`.
/// * If `is_urgent` is true and `prefs.quiet_hours.allow_urgent` is true,
///   quiet hours are bypassed so critical alerts deliver immediately.
/// * Otherwise, non-intrusive channels (`InApp`) stay active while intrusive
///   channels (`Push`, `Email`, `Sms`) are placed in `suppressed_channels`
///   with `defer_until` set to the exact UTC instant the quiet window ends.
pub fn enforce_quiet_hours(
    prefs: &NotificationPreferences,
    channels: &[NotificationChannel],
    now: DateTime<Utc>,
    is_urgent: bool,
) -> QuietHoursDecision {
    let qh = &prefs.quiet_hours;

    if !qh.enabled || qh.validate().is_err() || (is_urgent && qh.allow_urgent) {
        return QuietHoursDecision {
            suppressed: false,
            active_channels: channels.to_vec(),
            suppressed_channels: Vec::new(),
            defer_until: None,
        };
    }

    let offset_secs = i32::from(qh.timezone_offset_minutes) * 60;
    let offset = FixedOffset::east_opt(offset_secs)
        .unwrap_or_else(|| FixedOffset::east_opt(0).expect("UTC offset 0 is always valid"));
    let local_now = now.with_timezone(&offset);

    let now_mins = local_now.hour() * 60 + local_now.minute();
    let start_mins = qh.start_total_minutes();
    let end_mins = qh.end_total_minutes();

    let minutes_until_end: Option<i64> = if start_mins == end_mins {
        // Equal start and end with quiet hours enabled represents 24-hour DND.
        Some(24 * 60)
    } else if start_mins < end_mins {
        // Same-day window (e.g. 13:00 -> 15:00).
        if now_mins >= start_mins && now_mins < end_mins {
            Some(i64::from(end_mins - now_mins))
        } else {
            None
        }
    } else {
        // Overnight window crossing midnight (e.g. 22:00 -> 07:00).
        if now_mins >= start_mins {
            Some(i64::from((24 * 60 - now_mins) + end_mins))
        } else if now_mins < end_mins {
            Some(i64::from(end_mins - now_mins))
        } else {
            None
        }
    };

    let Some(remaining_mins) = minutes_until_end else {
        return QuietHoursDecision {
            suppressed: false,
            active_channels: channels.to_vec(),
            suppressed_channels: Vec::new(),
            defer_until: None,
        };
    };

    // Align defer_until to the exact end minute boundary in the user's timezone.
    let elapsed_subminute = Duration::seconds(i64::from(local_now.second()))
        + Duration::nanoseconds(i64::from(local_now.nanosecond()));
    let defer_until = now + Duration::minutes(remaining_mins) - elapsed_subminute;

    let mut active_channels = Vec::with_capacity(channels.len());
    let mut suppressed_channels = Vec::new();
    for &ch in channels {
        if ch.is_intrusive() {
            suppressed_channels.push(ch);
        } else {
            active_channels.push(ch);
        }
    }

    let suppressed = !suppressed_channels.is_empty();
    QuietHoursDecision {
        suppressed,
        active_channels,
        suppressed_channels,
        defer_until: if suppressed { Some(defer_until) } else { None },
    }
}

/// Route a notification payload to the appropriate channels based on a user's
/// global channel settings, per-event-category overrides, and quiet hours.
///
/// Channel resolution rule:
/// * Global channel switches act as a master kill-switch (`false` disables the
///   channel across all categories).
/// * When a category override exists, a channel is eligible iff it is enabled
///   both globally and for that category.
/// * When no category override exists, the user's global channel preferences
///   apply.
/// * Eligible channels are then filtered through [`enforce_quiet_hours`].
pub fn route_notification(
    prefs: &NotificationPreferences,
    payload: &NotificationPayload,
    now: DateTime<Utc>,
) -> RoutingDecision {
    let category_key = payload.category.trim().to_lowercase();
    let category_override = prefs.categories.get(&category_key);

    let eligible: Vec<NotificationChannel> = NotificationChannel::ALL
        .into_iter()
        .filter(|&channel| {
            let globally_enabled = prefs.channels.is_enabled(channel);
            if !globally_enabled {
                return false;
            }
            match category_override {
                Some(cat_prefs) => cat_prefs.is_enabled(channel),
                None => true,
            }
        })
        .collect();

    let qh_decision = enforce_quiet_hours(prefs, &eligible, now, payload.urgent);

    RoutingDecision {
        user_address: payload.user_address.clone(),
        category: category_key,
        deliver_channels: qh_decision.active_channels,
        deferred_channels: qh_decision.suppressed_channels,
        suppressed_by_quiet_hours: qh_decision.suppressed,
        defer_until: qh_decision.defer_until,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn utc(year: i32, month: u32, day: u32, hour: u32, min: u32, sec: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(year, month, day, hour, min, sec)
            .single()
            .unwrap()
    }

    fn sample_payload(category: &str, urgent: bool) -> NotificationPayload {
        NotificationPayload {
            user_address: "GUSER123".to_string(),
            category: category.to_string(),
            title: "Update".to_string(),
            message: "Something happened".to_string(),
            urgent,
            created_at: utc(2026, 6, 15, 12, 0, 0),
        }
    }

    #[test]
    fn route_notification_uses_global_defaults_without_category_override() {
        let prefs = NotificationPreferences::default_for("GUSER123");
        let payload = sample_payload("pool_resolved", false);
        let decision = route_notification(&prefs, &payload, utc(2026, 6, 15, 12, 0, 0));

        assert_eq!(
            decision.deliver_channels,
            vec![
                NotificationChannel::Push,
                NotificationChannel::Email,
                NotificationChannel::InApp,
            ]
        );
        assert!(decision.deferred_channels.is_empty());
        assert!(!decision.suppressed_by_quiet_hours);
        assert!(decision.defer_until.is_none());
    }

    #[test]
    fn route_notification_respects_category_override_and_global_master_switch() {
        let mut prefs = NotificationPreferences::default_for("GUSER123");
        prefs.channels = ChannelPreferences {
            push: true,
            email: false, // master off
            sms: true,
            in_app: true,
        };
        prefs.categories.insert(
            "marketing".to_string(),
            ChannelPreferences {
                push: false,
                email: true, // blocked by global master off
                sms: false,
                in_app: true,
            },
        );
        prefs.categories.insert(
            "event_canceled".to_string(),
            ChannelPreferences {
                push: true,
                email: true, // blocked by global master off
                sms: true,
                in_app: true,
            },
        );

        let mkt = route_notification(
            &prefs,
            &sample_payload("  Marketing ", false),
            utc(2026, 6, 15, 14, 0, 0),
        );
        assert_eq!(mkt.category, "marketing");
        assert_eq!(mkt.deliver_channels, vec![NotificationChannel::InApp]);

        let cancel = route_notification(
            &prefs,
            &sample_payload("event_canceled", true),
            utc(2026, 6, 15, 14, 0, 0),
        );
        assert_eq!(
            cancel.deliver_channels,
            vec![
                NotificationChannel::Push,
                NotificationChannel::Sms,
                NotificationChannel::InApp,
            ]
        );
    }

    #[test]
    fn enforce_quiet_hours_handles_overnight_window_and_timezone_offset() {
        let mut prefs = NotificationPreferences::default_for("GUSER123");
        prefs.channels.sms = true;
        prefs.quiet_hours = QuietHours {
            enabled: true,
            start_hour: 22,
            start_minute: 0,
            end_hour: 7,
            end_minute: 30,
            timezone_offset_minutes: -300, // UTC-5
            allow_urgent: true,
        };

        // 04:15 UTC == 23:15 local (inside 22:00..07:30 quiet hours).
        let now = utc(2026, 6, 16, 4, 15, 20);
        let decision = route_notification(&prefs, &sample_payload("pool_ending_soon", false), now);

        assert!(decision.suppressed_by_quiet_hours);
        assert_eq!(decision.deliver_channels, vec![NotificationChannel::InApp]);
        assert_eq!(
            decision.deferred_channels,
            vec![
                NotificationChannel::Push,
                NotificationChannel::Email,
                NotificationChannel::Sms,
            ]
        );
        // Local 07:30 on 2026-06-16 == 12:30:00 UTC.
        assert_eq!(decision.defer_until, Some(utc(2026, 6, 16, 12, 30, 0)));

        // Urgent notification bypasses quiet hours when allow_urgent is true.
        let urgent_decision =
            route_notification(&prefs, &sample_payload("security_alert", true), now);
        assert!(!urgent_decision.suppressed_by_quiet_hours);
        assert_eq!(urgent_decision.deliver_channels.len(), 4);
        assert!(urgent_decision.deferred_channels.is_empty());

        // 13:00 UTC == 08:00 local (outside quiet hours).
        let daytime = utc(2026, 6, 16, 13, 0, 0);
        let daytime_decision =
            route_notification(&prefs, &sample_payload("pool_ending_soon", false), daytime);
        assert!(!daytime_decision.suppressed_by_quiet_hours);
        assert_eq!(daytime_decision.deliver_channels.len(), 4);
    }

    #[test]
    fn enforce_quiet_hours_handles_same_day_window_and_disallowed_urgent() {
        let mut prefs = NotificationPreferences::default_for("GUSER123");
        prefs.quiet_hours = QuietHours {
            enabled: true,
            start_hour: 13,
            start_minute: 0,
            end_hour: 15,
            end_minute: 0,
            timezone_offset_minutes: 60, // UTC+1
            allow_urgent: false,
        };

        // 12:30 UTC == 13:30 local (inside 13:00..15:00).
        let now = utc(2026, 6, 15, 12, 30, 0);
        let qh = enforce_quiet_hours(
            &prefs,
            &[NotificationChannel::Push, NotificationChannel::InApp],
            now,
            true,
        );
        assert!(qh.suppressed);
        assert_eq!(qh.active_channels, vec![NotificationChannel::InApp]);
        assert_eq!(qh.suppressed_channels, vec![NotificationChannel::Push]);
        // Local 15:00 UTC+1 == 14:00 UTC.
        assert_eq!(qh.defer_until, Some(utc(2026, 6, 15, 14, 0, 0)));
    }

    #[test]
    fn validation_rejects_invalid_quiet_hours_and_categories() {
        let mut prefs = NotificationPreferences::default_for("GUSER123");
        prefs.quiet_hours.start_hour = 24;
        assert!(prefs.validated("GUSER123").is_err());

        prefs.quiet_hours = QuietHours::default();
        prefs.quiet_hours.timezone_offset_minutes = 900;
        assert!(prefs.validated("GUSER123").is_err());

        prefs.quiet_hours = QuietHours::default();
        prefs
            .categories
            .insert("bad category!".to_string(), ChannelPreferences::default());
        assert!(prefs.validated("GUSER123").is_err());

        prefs.categories.clear();
        assert!(prefs.validated("   ").is_err());
    }
}
