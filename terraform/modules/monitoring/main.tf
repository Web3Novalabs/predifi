# Prometheus + Grafana monitoring stack on a dedicated private instance.

variable "name_prefix" {
  type = string
}

variable "vpc_id" {
  type = string
}

variable "private_subnet_ids" {
  type = list(string)
}

variable "instance_type" {
  type = string
}

variable "ami_id" {
  type = string
}

variable "key_name" {
  type    = string
  default = null
}

variable "grafana_admin_user" {
  type    = string
  default = "admin"
}

variable "allowed_cidr_blocks" {
  type        = list(string)
  description = "CIDRs allowed to reach Grafana (3000) and Prometheus (9090)."
  default     = []
}

variable "prometheus_scrape_targets" {
  type        = list(string)
  description = "Hostnames to scrape (e.g. ALB DNS). Configured into prometheus.yml via user-data."
  default     = []
}

variable "alert_webhook_url" {
  type        = string
  description = "Webhook endpoint Alertmanager posts notifications to (Slack/PagerDuty/etc.)."
  default     = "http://127.0.0.1:9000/alerts"
}

resource "random_password" "grafana_admin" {
  length  = 24
  special = false
}

locals {
  scrape_list = join(", ", [for t in var.prometheus_scrape_targets : "\"${t}:8080\""])
  user_data   = <<-EOT
    #!/bin/bash
    set -euo pipefail
    if ! command -v docker >/dev/null 2>&1; then
      curl -fsSL https://get.docker.com | sh
      systemctl enable --now docker
    fi

    mkdir -p /opt/predifi-monitoring/prometheus/alerts
    mkdir -p /opt/predifi-monitoring/alertmanager
    cat >/opt/predifi-monitoring/prometheus/alerts/predifi_alerts.yml <<EOF
groups:
  - name: predifi_production_alerts
    rules:
      - alert: HighApiErrorRate
        expr: (sum(rate(app_http_requests_total{status=~"5.."}[5m])) / sum(rate(app_http_requests_total[5m]))) * 100 > 1
        for: 2m
        labels:
          severity: critical
        annotations:
          summary: "API HTTP 5xx error rate exceeded 1%"
      - alert: HighP99Latency
        expr: histogram_quantile(0.99, sum(rate(app_http_request_duration_seconds_bucket[5m])) by (le)) > 0.5
        for: 3m
        labels:
          severity: warning
        annotations:
          summary: "API p99 latency is greater than 500ms"
      - alert: WorkerQueueBacklog
        expr: app_worker_queue_depth > 50
        for: 3m
        labels:
          severity: warning
        annotations:
          summary: "Worker queue depth exceeded 50 jobs"
      - alert: WorkerDLQBacklog
        expr: app_worker_dlq_depth > 10
        for: 2m
        labels:
          severity: critical
        annotations:
          summary: "Worker dead-letter queue (DLQ) backlog exceeded 10 jobs"
      - alert: DatabaseConnectionPoolSaturated
        expr: db_pool_utilization_ratio > 0.8
        for: 2m
        labels:
          severity: warning
        annotations:
          summary: "Database connection pool utilization exceeded 80%"
      - alert: DatabaseConnectionPoolCritical
        expr: db_pool_utilization_ratio > 0.95
        for: 1m
        labels:
          severity: critical
        annotations:
          summary: "Database connection pool utilization exceeded 95%"
      - alert: DatabaseQueryFailures
        expr: sum(rate(app_db_queries_total{result="error"}[5m])) > 5
        for: 1m
        labels:
          severity: critical
        annotations:
          summary: "Database query error spike detected"
      - alert: DatabaseConnectionPoolExhausted
        expr: db_pool_available_connections <= 0
        for: 1m
        labels:
          severity: critical
        annotations:
          summary: "Database connection pool exhausted (no available connections)"
      - alert: HighRedisErrors
        expr: sum(rate(app_redis_operations_total{result="error"}[5m])) > 10
        for: 2m
        labels:
          severity: warning
        annotations:
          summary: "High Redis operation error rate"
      - alert: RedisMemoryUsageHigh
        expr: (redis_memory_used_bytes / redis_memory_max_bytes) * 100 > 80
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "Redis memory usage exceeded 80%"
      - alert: ContractInteractionFailures
        expr: sum(rate(app_contract_interactions_total{result="error"}[5m])) > 0
        for: 1m
        labels:
          severity: critical
        annotations:
          summary: "Smart contract interaction failure detected"
      - alert: BackendMemoryHigh
        expr: (app_memory_used_bytes / app_memory_total_bytes) * 100 > 90
        for: 2m
        labels:
          severity: critical
        annotations:
          summary: "Backend memory usage exceeded 90% threshold"
      - alert: BackendOutOfMemoryEvents
        expr: increase(app_oom_events_total[5m]) > 0
        for: 0m
        labels:
          severity: critical
        annotations:
          summary: "Backend out-of-memory event detected"
EOF

    cat >/opt/predifi-monitoring/prometheus/prometheus.yml <<EOF
global:
  scrape_interval: 15s
  evaluation_interval: 15s
rule_files:
  - /etc/prometheus/alerts/*.yml
alerting:
  alertmanagers:
    - static_configs:
        - targets: ["alertmanager:9093"]
scrape_configs:
  - job_name: predifi
    metrics_path: /metrics
    static_configs:
      - targets: [${local.scrape_list}]
EOF

    cat >/opt/predifi-monitoring/alertmanager/alertmanager.yml <<EOF
global:
  resolve_timeout: 5m
route:
  receiver: default
  group_by: ["alertname", "severity"]
  group_wait: 30s
  group_interval: 5m
  repeat_interval: 3h
receivers:
  - name: default
    webhook_configs:
      - url: "${var.alert_webhook_url}"
        send_resolved: true
EOF

    docker rm -f prometheus grafana alertmanager 2>/dev/null || true
    docker network create predifi-monitoring >/dev/null 2>&1 || true

    docker run -d --name alertmanager --restart=always \
      --network predifi-monitoring \
      -p 9093:9093 \
      -v /opt/predifi-monitoring/alertmanager/alertmanager.yml:/etc/alertmanager/alertmanager.yml \
      prom/alertmanager:v0.27.0

    docker run -d --name prometheus --restart=always \
      --network predifi-monitoring \
      -p 9090:9090 \
      -v /opt/predifi-monitoring/prometheus/prometheus.yml:/etc/prometheus/prometheus.yml \
      -v /opt/predifi-monitoring/prometheus/alerts:/etc/prometheus/alerts \
      prom/prometheus:v2.54.1

    docker run -d --name grafana --restart=always \
      --network predifi-monitoring \
      -p 3000:3000 \
      -e GF_SECURITY_ADMIN_USER=${var.grafana_admin_user} \
      -e GF_SECURITY_ADMIN_PASSWORD=${random_password.grafana_admin.result} \
      grafana/grafana:11.2.0
  EOT
}

resource "aws_security_group" "monitoring" {
  name_prefix = "${var.name_prefix}-mon-"
  description = "PrediFi Prometheus + Grafana"
  vpc_id      = var.vpc_id

  dynamic "ingress" {
    for_each = length(var.allowed_cidr_blocks) > 0 ? [1] : []
    content {
      description = "Grafana UI"
      from_port   = 3000
      to_port     = 3000
      protocol    = "tcp"
      cidr_blocks = var.allowed_cidr_blocks
    }
  }

  dynamic "ingress" {
    for_each = length(var.allowed_cidr_blocks) > 0 ? [1] : []
    content {
      description = "Prometheus UI"
      from_port   = 9090
      to_port     = 9090
      protocol    = "tcp"
      cidr_blocks = var.allowed_cidr_blocks
    }
  }

  egress {
    from_port   = 0
    to_port     = 0
    protocol    = "-1"
    cidr_blocks = ["0.0.0.0/0"]
  }

  tags = {
    Name = "${var.name_prefix}-monitoring-sg"
  }

  lifecycle {
    create_before_destroy = true
  }
}

resource "aws_instance" "monitoring" {
  ami                    = var.ami_id
  instance_type          = var.instance_type
  subnet_id              = var.private_subnet_ids[0]
  vpc_security_group_ids = [aws_security_group.monitoring.id]
  key_name               = var.key_name
  user_data              = local.user_data

  root_block_device {
    volume_size = 40
    encrypted   = true
  }

  tags = {
    Name = "${var.name_prefix}-monitoring"
  }
}

output "instance_id" {
  value = aws_instance.monitoring.id
}

output "grafana_private_dns" {
  value = aws_instance.monitoring.private_dns
}

output "prometheus_private_dns" {
  value = aws_instance.monitoring.private_dns
}

output "grafana_admin_password" {
  value     = random_password.grafana_admin.result
  sensitive = true
}

output "security_group_id" {
  value = aws_security_group.monitoring.id
}
