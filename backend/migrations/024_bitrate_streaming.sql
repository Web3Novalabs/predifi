-- Bitrate streaming tables for adaptive video quality management
-- Migration: 024_bitrate_streaming.sql
-- Description: Creates tables for tracking buffering events and bitrate switches

-- Create buffering_events table
CREATE TABLE IF NOT EXISTS buffering_events (
    id BIGSERIAL PRIMARY KEY,
    pool_id BIGINT NOT NULL,
    user_address VARCHAR(56),
    is_buffering BOOLEAN NOT NULL,
    duration_ms BIGINT,
    quality_tier VARCHAR(16),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Create bitrate_switches table
CREATE TABLE IF NOT EXISTS bitrate_switches (
    id BIGSERIAL PRIMARY KEY,
    pool_id BIGINT NOT NULL,
    user_address VARCHAR(56),
    from_tier VARCHAR(16) NOT NULL,
    to_tier VARCHAR(16) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Create indexes for common queries
CREATE INDEX IF NOT EXISTS idx_buffering_events_pool_id ON buffering_events(pool_id);
CREATE INDEX IF NOT EXISTS idx_buffering_events_created_at ON buffering_events(created_at);
CREATE INDEX IF NOT EXISTS idx_buffering_events_user_address ON buffering_events(user_address) WHERE user_address IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_bitrate_switches_pool_id ON bitrate_switches(pool_id);
CREATE INDEX IF NOT EXISTS idx_bitrate_switches_created_at ON bitrate_switches(created_at);
CREATE INDEX IF NOT EXISTS idx_bitrate_switches_user_address ON bitrate_switches(user_address) WHERE user_address IS NOT NULL;

-- Create composite indexes for common query patterns
CREATE INDEX IF NOT EXISTS idx_buffering_events_pool_created ON buffering_events(pool_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_bitrate_switches_pool_created ON bitrate_switches(pool_id, created_at DESC);