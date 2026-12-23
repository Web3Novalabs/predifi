-- Chat Moderation System
-- Adds tables and functions for real-time chat moderation in livestream events

-- Create table for banned users
CREATE TABLE IF NOT EXISTS chat_banned_users (
    id BIGSERIAL PRIMARY KEY,
    pool_id BIGINT NOT NULL,
    user_address VARCHAR(255) NOT NULL,
    reason TEXT NOT NULL,
    banned_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    banned_until TIMESTAMP WITH TIME ZONE,
    banned_by VARCHAR(255) NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    CONSTRAINT fk_chat_banned_users_pools FOREIGN KEY (pool_id) REFERENCES pools(id) ON DELETE CASCADE,
    UNIQUE(pool_id, user_address)
);

CREATE INDEX idx_chat_banned_users_pool_id ON chat_banned_users(pool_id);
CREATE INDEX idx_chat_banned_users_user_address ON chat_banned_users(user_address);
CREATE INDEX idx_chat_banned_users_banned_at ON chat_banned_users(banned_at DESC);

-- Create table for muted users
CREATE TABLE IF NOT EXISTS chat_muted_users (
    id BIGSERIAL PRIMARY KEY,
    pool_id BIGINT NOT NULL,
    user_address VARCHAR(255) NOT NULL,
    muted_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    muted_until TIMESTAMP WITH TIME ZONE,
    muted_by VARCHAR(255) NOT NULL,
    reason TEXT,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    CONSTRAINT fk_chat_muted_users_pools FOREIGN KEY (pool_id) REFERENCES pools(id) ON DELETE CASCADE,
    UNIQUE(pool_id, user_address)
);

CREATE INDEX idx_chat_muted_users_pool_id ON chat_muted_users(pool_id);
CREATE INDEX idx_chat_muted_users_user_address ON chat_muted_users(user_address);
CREATE INDEX idx_chat_muted_users_muted_at ON chat_muted_users(muted_at DESC);

-- Create table for word filters
CREATE TABLE IF NOT EXISTS chat_word_filters (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    pool_id BIGINT NOT NULL,
    pattern VARCHAR(255) NOT NULL,
    replacement VARCHAR(255) NOT NULL,
    case_sensitive BOOLEAN NOT NULL DEFAULT FALSE,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_by VARCHAR(255) NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    CONSTRAINT fk_chat_word_filters_pools FOREIGN KEY (pool_id) REFERENCES pools(id) ON DELETE CASCADE
);

CREATE INDEX idx_chat_word_filters_pool_id ON chat_word_filters(pool_id);
CREATE INDEX idx_chat_word_filters_enabled ON chat_word_filters(enabled);

-- Create table for slow mode configuration
CREATE TABLE IF NOT EXISTS chat_slow_mode (
    id BIGSERIAL PRIMARY KEY,
    pool_id BIGINT NOT NULL UNIQUE,
    enabled BOOLEAN NOT NULL DEFAULT FALSE,
    seconds_between_messages INT NOT NULL DEFAULT 5,
    enabled_by VARCHAR(255) NOT NULL,
    enabled_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    CONSTRAINT fk_chat_slow_mode_pools FOREIGN KEY (pool_id) REFERENCES pools(id) ON DELETE CASCADE
);

CREATE INDEX idx_chat_slow_mode_pool_id ON chat_slow_mode(pool_id);
CREATE INDEX idx_chat_slow_mode_enabled ON chat_slow_mode(enabled);

-- Create table for moderation logs/audit trail
CREATE TABLE IF NOT EXISTS chat_moderation_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    pool_id BIGINT NOT NULL,
    moderator_address VARCHAR(255) NOT NULL,
    action VARCHAR(50) NOT NULL,
    target_user VARCHAR(255),
    details TEXT NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    CONSTRAINT fk_chat_moderation_logs_pools FOREIGN KEY (pool_id) REFERENCES pools(id) ON DELETE CASCADE
);

CREATE INDEX idx_chat_moderation_logs_pool_id ON chat_moderation_logs(pool_id);
CREATE INDEX idx_chat_moderation_logs_created_at ON chat_moderation_logs(created_at DESC);
CREATE INDEX idx_chat_moderation_logs_action ON chat_moderation_logs(action);
CREATE INDEX idx_chat_moderation_logs_target_user ON chat_moderation_logs(target_user);

-- Create table for moderated messages
CREATE TABLE IF NOT EXISTS chat_moderated_messages (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    pool_id BIGINT NOT NULL,
    user_address VARCHAR(255) NOT NULL,
    original_message TEXT NOT NULL,
    moderated_message TEXT NOT NULL,
    filtered_words TEXT[] NOT NULL DEFAULT '{}',
    blocked BOOLEAN NOT NULL DEFAULT FALSE,
    block_reason TEXT,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    CONSTRAINT fk_chat_moderated_messages_pools FOREIGN KEY (pool_id) REFERENCES pools(id) ON DELETE CASCADE
);

CREATE INDEX idx_chat_moderated_messages_pool_id ON chat_moderated_messages(pool_id);
CREATE INDEX idx_chat_moderated_messages_created_at ON chat_moderated_messages(created_at DESC);
CREATE INDEX idx_chat_moderated_messages_user_address ON chat_moderated_messages(user_address);
CREATE INDEX idx_chat_moderated_messages_blocked ON chat_moderated_messages(blocked);

-- Create helper function to check if user is banned
CREATE OR REPLACE FUNCTION is_user_banned(p_pool_id BIGINT, p_user_address VARCHAR(255))
RETURNS BOOLEAN AS $$
BEGIN
    RETURN EXISTS (
        SELECT 1 FROM chat_banned_users
        WHERE pool_id = p_pool_id
        AND user_address = p_user_address
        AND (banned_until IS NULL OR banned_until > NOW())
    );
END;
$$ LANGUAGE plpgsql STABLE;

-- Create helper function to check if user is muted
CREATE OR REPLACE FUNCTION is_user_muted(p_pool_id BIGINT, p_user_address VARCHAR(255))
RETURNS BOOLEAN AS $$
BEGIN
    RETURN EXISTS (
        SELECT 1 FROM chat_muted_users
        WHERE pool_id = p_pool_id
        AND user_address = p_user_address
        AND (muted_until IS NULL OR muted_until > NOW())
    );
END;
$$ LANGUAGE plpgsql STABLE;

-- Create helper function to get slow mode config
CREATE OR REPLACE FUNCTION get_slow_mode_config(p_pool_id BIGINT)
RETURNS TABLE(enabled BOOLEAN, seconds_between_messages INT) AS $$
BEGIN
    RETURN QUERY
    SELECT chat_slow_mode.enabled, chat_slow_mode.seconds_between_messages
    FROM chat_slow_mode
    WHERE pool_id = p_pool_id;
END;
$$ LANGUAGE plpgsql STABLE;

-- Create helper function to log moderation action
CREATE OR REPLACE FUNCTION log_moderation_action(
    p_pool_id BIGINT,
    p_moderator_address VARCHAR(255),
    p_action VARCHAR(50),
    p_target_user VARCHAR(255),
    p_details TEXT
)
RETURNS UUID AS $$
DECLARE
    v_log_id UUID;
BEGIN
    INSERT INTO chat_moderation_logs (pool_id, moderator_address, action, target_user, details)
    VALUES (p_pool_id, p_moderator_address, p_action, p_target_user, p_details)
    RETURNING id INTO v_log_id;
    RETURN v_log_id;
END;
$$ LANGUAGE plpgsql;

-- Comments for documentation
COMMENT ON TABLE chat_banned_users IS 'Tracks users banned from chat in specific pools';
COMMENT ON TABLE chat_muted_users IS 'Tracks users muted in specific pools';
COMMENT ON TABLE chat_word_filters IS 'Word patterns that should be filtered in chat messages';
COMMENT ON TABLE chat_slow_mode IS 'Slow mode configuration for pools (rate limiting)';
COMMENT ON TABLE chat_moderation_logs IS 'Audit trail of all moderation actions';
COMMENT ON TABLE chat_moderated_messages IS 'Log of all messages that were moderated';

COMMENT ON FUNCTION is_user_banned(BIGINT, VARCHAR) IS 'Check if a user is currently banned from a pool';
COMMENT ON FUNCTION is_user_muted(BIGINT, VARCHAR) IS 'Check if a user is currently muted in a pool';
COMMENT ON FUNCTION get_slow_mode_config(BIGINT) IS 'Get slow mode configuration for a pool';
COMMENT ON FUNCTION log_moderation_action(BIGINT, VARCHAR, VARCHAR, VARCHAR, TEXT) IS 'Log a moderation action';
