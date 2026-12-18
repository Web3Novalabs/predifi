-- Migration: admin user management and activity audit logs (#2318)
--
-- Strictly additive schema for platform-wide user account administration:
-- 1. `user_accounts`: stores per-address platform roles, account suspension
--    metadata, and soft-deletion timestamps.
-- 2. `user_audit_logs`: immutable audit trail of administrative actions
--    (role updates, suspensions, reinstatements, GDPR operations).

CREATE TABLE IF NOT EXISTS user_accounts (
    user_address      TEXT         PRIMARY KEY,
    role              VARCHAR(32)  NOT NULL DEFAULT 'user'
                                   CHECK (role IN ('user', 'moderator', 'operator', 'admin')),
    status            VARCHAR(32)  NOT NULL DEFAULT 'active'
                                   CHECK (status IN ('active', 'suspended', 'deleted')),
    suspended_reason  TEXT,
    suspended_at      TIMESTAMPTZ,
    suspended_until   TIMESTAMPTZ,
    deleted_at        TIMESTAMPTZ,
    created_at        TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    updated_at        TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_user_accounts_role ON user_accounts (role);
CREATE INDEX IF NOT EXISTS idx_user_accounts_status ON user_accounts (status);
CREATE INDEX IF NOT EXISTS idx_user_accounts_updated_at ON user_accounts (updated_at DESC);

CREATE TABLE IF NOT EXISTS user_audit_logs (
    id            BIGSERIAL    PRIMARY KEY,
    user_address  TEXT         NOT NULL,
    actor         TEXT         NOT NULL,
    action        VARCHAR(64)  NOT NULL,
    details_json  TEXT         NOT NULL DEFAULT '{}',
    created_at    TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_user_audit_logs_user_created
    ON user_audit_logs (user_address, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_user_audit_logs_action_created
    ON user_audit_logs (action, created_at DESC);
