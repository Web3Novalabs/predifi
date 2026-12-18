-- Migration: per-channel & per-category notification preferences with quiet hours (#2298)
--
-- Additive migration introducing `user_notification_preferences` so users can
-- configure delivery channels (push, email, sms, in_app), per-event-category
-- overrides, and timezone-aware quiet hours.

CREATE TABLE IF NOT EXISTS user_notification_preferences (
    user_address TEXT        NOT NULL PRIMARY KEY,
    preferences  JSONB       NOT NULL DEFAULT '{}'::jsonb,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_user_notification_preferences_updated_at
    ON user_notification_preferences (updated_at);
