# Log Aggregation Pipeline

PrediFi uses a Loki + Promtail + Grafana pipeline for centralized log aggregation in local/dev environments.

## Components

| Component | Role | Config |
|---|---|---|
| **Loki** (`grafana/loki:3.3.2`) | Stores/indexes log streams and evaluates ruler alerts | `docker/loki/loki-config.yml` |
| **Promtail** (`grafana/promtail:3.3.2`) | Discovers Docker containers and ships logs to Loki | `docker/promtail/promtail-config.yml` |
| **Grafana** (`grafana/grafana:11.4.0`) | Dashboards and alert visibility | `docker/grafana/provisioning/*`, `docker/grafana/dashboards/*` |

The stack is enabled via Docker Compose profile `logging` (see `docker-compose.yml`).

## Run

```bash
# Start app + log aggregation
docker compose --profile logging up

# Or attach logging to an already-running stack
docker compose --profile logging up loki promtail grafana
```

- Grafana: http://localhost:3002 (default admin/admin from compose env)
- Loki API: http://localhost:3100
- Dashboard: http://localhost:3002/d/predifi-logs

## Log Shipping

Promtail uses Docker service discovery (`unix:///var/run/docker.sock`) and ships `stdout`/`stderr` from containers in the `predifi` compose project. It applies labels:

- `job=predifi`
- `service=<compose service name>` (e.g. `backend`, `backend-seed`, `frontend`)
- `container=<container name>`

## Structured Parsing

Backend services emit structured JSON logs via `tracing-subscriber` by default (`PREDIFI_LOG_FORMAT=pretty` disables JSON for local human-readable output).

For `service=~"backend|backend-seed"`, Promtail parses JSON fields:

- labels: `level`, `span_name`, `target` (low cardinality)
- structured metadata: `correlation_id`, `route` (high cardinality, queryable without label explosion)
- timestamp: `timestamp` (RFC3339 nano)
- output line: `message`

Non-backend services are shipped as plain text.

## Dashboards

`docker/grafana/dashboards/predifi-logs.json` provisions **PrediFi — Logs & Error Trends** with:

- log volume over time by level
- error trend / error-rate panels
- live backend error stream

Provisioning is file-based (`docker/grafana/provisioning/dashboards/predifi-logs.yml`).

## Alerting

Log-based alert rules are defined in `docker/loki/rules/fake/predifi-log-alerts.yml` and evaluated by Loki ruler:

- **BackendErrorLogSpike** (critical): sustained backend ERROR rate.
- **BackendPanic** (critical): Rust panic detected in logs.
- **DatabaseErrorLogs** (warning): repeated DB/SQLx/connection pool errors.
- **NoBackendLogs** (warning): no backend logs received (service or shipper down).

Grafana's Loki datasource has `manageAlerts: true`, so rules are visible in Grafana Alerting. Local compose does not include Alertmanager routing; production should wire Alertmanager/contact points.

## Operations / Troubleshooting

```bash
# Check service status
docker compose --profile logging ps

# Inspect promtail/loki logs
docker compose --profile logging logs promtail loki

# Query Loki directly (example)
curl -G http://localhost:3100/loki/api/v1/query --data-urlencode 'query={job="predifi",service="backend"}'
```

Retention is set to 7 days in local Loki config. For production, use managed object storage/retention and external alert routing.
