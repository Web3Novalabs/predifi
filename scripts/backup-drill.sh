#!/usr/bin/env bash
set -euo pipefail

# Quarterly backup/restore drill helper for PrediFi Postgres.
# This script does NOT run against production. It restores a snapshot/PITR copy
# into an isolated instance and records timing for RTO/RPO evidence.
#
# Required env:
#   SOURCE_DB_INSTANCE_IDENTIFIER  - production RDS instance id (source only)
#   TARGET_DB_INSTANCE_IDENTIFIER  - scratch restore instance id
# Optional env:
#   RESTORE_TO_TIME                - ISO-8601 UTC timestamp for PITR
#   AWS_REGION                     - AWS region (defaults to aws cli config)
#
# Usage:
#   SOURCE_DB_INSTANCE_IDENTIFIER=predifi-pg \
#   TARGET_DB_INSTANCE_IDENTIFIER=predifi-pg-drill-$(date +%Y%m%d) \
#   ./scripts/backup-drill.sh

: "${SOURCE_DB_INSTANCE_IDENTIFIER:?set SOURCE_DB_INSTANCE_IDENTIFIER}"
: "${TARGET_DB_INSTANCE_IDENTIFIER:?set TARGET_DB_INSTANCE_IDENTIFIER}"

start_epoch=$(date +%s)

echo "==> Starting RDS restore drill"
echo "    source: ${SOURCE_DB_INSTANCE_IDENTIFIER}"
echo "    target: ${TARGET_DB_INSTANCE_IDENTIFIER}"

if [[ -n "${RESTORE_TO_TIME:-}" ]]; then
  aws rds restore-db-instance-to-point-in-time \
    --source-db-instance-identifier "$SOURCE_DB_INSTANCE_IDENTIFIER" \
    --target-db-instance-identifier "$TARGET_DB_INSTANCE_IDENTIFIER" \
    --restore-time "$RESTORE_TO_TIME" \
    --no-publicly-accessible
else
  aws rds restore-db-instance-to-point-in-time \
    --source-db-instance-identifier "$SOURCE_DB_INSTANCE_IDENTIFIER" \
    --target-db-instance-identifier "$TARGET_DB_INSTANCE_IDENTIFIER" \
    --use-latest-restorable-time \
    --no-publicly-accessible
fi

echo "==> Waiting for restored instance to become available..."
aws rds wait db-instance-available --db-instance-identifier "$TARGET_DB_INSTANCE_IDENTIFIER"

end_epoch=$(date +%s)
elapsed=$((end_epoch - start_epoch))

cat <<REPORT

Restore drill completed.
- Target instance: ${TARGET_DB_INSTANCE_IDENTIFIER}
- Restore mode: ${RESTORE_TO_TIME:-latest-restorable-time}
- Elapsed seconds: ${elapsed}

Next steps (record in quarterly drill report):
1. Verify restored endpoint connectivity from an isolated environment.
2. Run backend smoke checks against the restored DB (health/read + test write on scratch only).
3. Record measured RTO/RPO against docs/backup-disaster-recovery.md targets.
4. Delete the scratch instance/snapshot after evidence is captured.
REPORT
