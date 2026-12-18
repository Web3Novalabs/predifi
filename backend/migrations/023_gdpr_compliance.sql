-- Migration: GDPR data export and right-to-deletion compliance (#2311)
--
-- Strictly additive schema supporting GDPR Article 17 (right to erasure)
-- and Article 20 (data portability) while preserving anonymized analytics:
-- 1. `gdpr_deletion_requests`: tracks cascading soft-deletion requests and
--    completion metrics.
-- 2. `gdpr_anonymized_analytics`: retains aggregate platform analytics under
--    one-way pseudonymous IDs (`anon_<48-hex>`, <= 56 chars) after user PII
--    is scrubbed.

CREATE TABLE IF NOT EXISTS gdpr_deletion_requests (
    id                  BIGSERIAL    PRIMARY KEY,
    user_address        TEXT         NOT NULL,
    anonymized_id       VARCHAR(56)  NOT NULL,
    status              VARCHAR(32)  NOT NULL DEFAULT 'pending'
                                     CHECK (status IN ('pending', 'processing', 'completed', 'failed')),
    reason              TEXT,
    requested_at        TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    completed_at        TIMESTAMPTZ,
    records_deleted     BIGINT       NOT NULL DEFAULT 0,
    records_anonymized  BIGINT       NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_gdpr_deletion_requests_user
    ON gdpr_deletion_requests (user_address, requested_at DESC);

CREATE INDEX IF NOT EXISTS idx_gdpr_deletion_requests_status
    ON gdpr_deletion_requests (status);

CREATE TABLE IF NOT EXISTS gdpr_anonymized_analytics (
    anonymized_id     VARCHAR(56)  PRIMARY KEY,
    prediction_count  BIGINT       NOT NULL DEFAULT 0,
    total_volume      BIGINT       NOT NULL DEFAULT 0,
    total_winnings    BIGINT       NOT NULL DEFAULT 0,
    pools_created     BIGINT       NOT NULL DEFAULT 0,
    referrals_made    BIGINT       NOT NULL DEFAULT 0,
    anonymized_at     TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);
