-- Development-only database initialisation script.
--
-- Executed once by PostgreSQL on first container start (initdb.d convention).
-- The Rust `predifi-seed` binary (db-seed service) runs SQLx migrations and
-- inserts deterministic sample data after the container is healthy.
--
-- Add any extra roles, extensions, or seed fixtures here that the Rust seeder
-- does not cover. This file is idempotent so it is safe to edit and re-run
-- by destroying the postgres-data volume and restarting.

-- Enable pg_stat_statements for local query analysis (optional, dev only).
CREATE EXTENSION IF NOT EXISTS pg_stat_statements;

-- Read-only role useful for local BI tooling (e.g. connecting TablePlus).
DO $$
BEGIN
  IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'predifi_readonly') THEN
    CREATE ROLE predifi_readonly WITH LOGIN PASSWORD 'readonly' NOSUPERUSER NOCREATEDB NOCREATEROLE;
  END IF;
END $$;

GRANT CONNECT ON DATABASE predifi TO predifi_readonly;
-- Grants on existing tables; run again after migrations if needed.
GRANT USAGE ON SCHEMA public TO predifi_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT SELECT ON TABLES TO predifi_readonly;
