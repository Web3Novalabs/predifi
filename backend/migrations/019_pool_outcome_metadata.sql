-- Migration: capture per-outcome metadata for multi-outcome pools (#1932)
--
-- The on-chain `pool_created` event already carries `options_count` and
-- `outcome_descriptions` (see
-- contract/contracts/predifi-contract/src/events.rs::PoolCreatedEvent), but
-- the backend indexer previously discarded both fields when decoding the
-- event, so the API had nothing to serve beyond a bare numeric outcome
-- index. The frontend pool-detail view already renders an arbitrary-length
-- `odds` array (one row per outcome, not hardcoded to binary) and declares
-- an `outcome_descriptions` field in its API type, but never received real
-- data for it. This migration adds the missing columns so the indexer can
-- persist them and the API can return them.
--
-- Version 019 is used because earlier migration files had duplicate SQLx
-- version prefixes. This repository has not deployed those migrations, so
-- assigning unique versions keeps the migration history executable.

ALTER TABLE pools
    ADD COLUMN IF NOT EXISTS options_count INTEGER NOT NULL DEFAULT 2,
    ADD COLUMN IF NOT EXISTS outcome_descriptions TEXT[] NOT NULL DEFAULT '{}';
