# Production Deployment Guide

This guide covers deploying SRA Engine in production environments with best practices for security, scalability, and reliability.

## Table of Contents

- [Prerequisites](#prerequisites)
- [Deployment Options](#deployment-options)
- [Docker Deployment](#docker-deployment)
- [Kubernetes Deployment](#kubernetes-deployment)
- [Binary Deployment](#binary-deployment)
- [Configuration Management](#configuration-management)
- [Monitoring & Observability](#monitoring--observability)
- [Security Hardening](#security-hardening)
- [Performance Tuning](#performance-tuning)
- [Backup & Recovery](#backup--recovery)
- [Troubleshooting](#troubleshooting)

---

## Prerequisites

### System Requirements

**Minimum (Single Instance)**:
- CPU: 2 cores
- RAM: 2 GB
- Storage: 10 GB
- Network: 100 Mbps

**Recommended (Production)**:
- CPU: 4+ cores
- RAM: 8 GB
- Storage: 50 GB SSD
- Network: 1 Gbps

### Software Requirements

- Docker 24.0+ (for container deployment)
- Kubernetes 1.27+ (for K8s deployment)
- PostgreSQL 14+ (if using database features)
- Nginx/Traefik (for reverse proxy)
- Linux kernel 5.4+ (recommended)

---

## Deployment Options

### Comparison Matrix

| Method | Complexity | Scalability | Maintenance | Best For |
|--------|------------|-------------|-------------|----------|
| Docker | Low | Medium | Low | Single server, development |
| Docker Compose | Low | Medium | Medium | Small deployments |
| Kubernetes | High | High | Medium | Enterprise, cloud-native |
| Binary | Very Low | Low | High | Edge devices, IoT |

---

## Docker Deployment

### 1. Pull the Image

```bash
# From GitHub Container Registry
docker pull ghcr.io/yourusername/sra-engine:latest

# Or from Docker Hub
docker pull sraengine/sra-engine:latest
```

### 2. Prepare Configuration

```bash
# Create directories
mkdir -p /opt/sra-engine/{config,logs,data,snapshots}

# Create configuration
cat > /opt/sra-engine/config/engine.toml << 'EOF'
init_cs = 0.4
cs_min = 0.05
cs_max = 0.9
alpha_cs = 0.05
beta_error = 0.7
gamma_var = 0.3
delta = 0.1
beta_smooth = 0.2
alpha_var = 0.85
cs_mode = "adaptive"
state_save_interval = 100
EOF
```

### 3. Run Container

```bash
docker run -d \
  --name sra-engine \
  --restart unless-stopped \
  -p 8080:8080 \
  -v /opt/sra-engine/config:/app/config:ro \
  -v /opt/sra-engine/logs:/app/logs \
  -v /opt/sra-engine/data:/app/data \
  -v /opt/sra-engine/snapshots:/app/snapshots \
  -e RUST_LOG=info \
  -e SRA_API_KEY=${SRA_API_KEY} \
  --memory 2g \
  --cpus 2 \
  --health-cmd "curl -f http://localhost:8080/health || exit 1" \
  --health-interval 30s \
  --health-timeout 5s \
  --health-retries 3 \
  ghcr.io/yourusername/sra-engine:latest
```

### 4. Verify Deployment

```bash
# Check container status
docker ps | grep sra-engine

# View logs
docker logs -f sra-engine

# Test health endpoint
curl http://localhost:8080/health
```

---

## Docker Compose Deployment

### 1. Full Stack Setup

```yaml
# docker-compose.prod.yml
version: '3.8'

services:
  sra-engine:
    image: ghcr.io/yourusername/sra-engine:latest
    container_name: sra-engine
    restart: unless-stopped
    ports:
      - "8080:8080"
    volumes:
      - ./config:/app/config:ro
      - ./logs:/app/logs
      - ./data:/app/data
      - ./snapshots:/app/snapshots
    environment:
      - RUST_LOG=info
      - DATABASE_URL=postgresql://sra:${DB_PASSWORD}@postgres:5432/sra_engine
      - REDIS_URL=redis://redis:6379
      - SRA_API_KEY=${SRA_API_KEY}
    depends_on:
      postgres:
        condition: service_healthy
      redis:
        condition: service_healthy
    healthcheck:
      test: ["CMD", "curl", "-f", "http://localhost:8080/health"]
      interval: 30s
      timeout: 5s
      retries: 3
      start_period: 10s
    deploy:
      resources:
        limits:
          cpus: '2'
          memory: 2G
        reservations:
          cpus: '1'
          memory: 1G
    networks:
      - sra-network

  postgres:
    image: postgres:16-alpine
    container_name: sra-postgres
    restart: unless-stopped
    environment:
      - POSTGRES_DB=sra_engine
      - POSTGRES_USER=sra
      - POSTGRES_PASSWORD=${DB_PASSWORD}
    volumes:
      - postgres-data:/var/lib/postgresql/data
      - ./init.sql:/docker-entrypoint-initdb.d/init.sql
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U sra"]
      interval: 10s
      timeout: 5s
      retries: 5
    networks:
      - sra-network

  redis:
    image: redis:7-alpine
    container_name: sra-redis
    restart: unless-stopped
    command: redis-server --requirepass ${REDIS_PASSWORD} --maxmemory 256mb --maxmemory-policy allkeys-lru
    volumes:
      - redis-data:/data
    healthcheck:
      test: ["CMD", "redis-cli", "ping"]
      interval: 10s
      timeout: 3s
      retries: 5
    networks:
      - sra-network

  nginx:
    image: nginx:alpine
    container_name: sra-nginx
    restart: unless-stopped
    ports:
      - "80:80"
      - "443:443"
    volumes:
      - ./nginx.conf:/etc/nginx/nginx.conf:ro
      - ./ssl:/etc/nginx/ssl:ro
      - ./logs/nginx:/var/log/nginx
    depends_on:
      - sra-engine
    networks:
      - sra-network

  prometheus:
    image: prom/prometheus:latest
    container_name: sra-prometheus
    restart: unless-stopped
    ports:
      - "9090:9090"
    volumes:
      - ./prometheus.yml:/etc/prometheus/prometheus.yml:ro
      - prometheus-data:/prometheus
    command:
      - '--config.file=/etc/prometheus/prometheus.yml'
      - '--storage.tsdb.path=/prometheus'
      - '--storage.tsdb.retention.time=30d'
    networks:
      - sra-network

  grafana:
    image: grafana/grafana:latest
    container_name: sra-grafana
    restart: unless-stopped
    ports:
      - "3000:3000"
    environment:
      - GF_SECURITY_ADMIN_PASSWORD=${GRAFANA_PASSWORD}
      - GF_INSTALL_PLUGINS=redis-datasource
    volumes:
      - grafana-data:/var/lib/grafana
      - ./grafana/dashboards:/etc/grafana/provisioning/dashboards
      - ./grafana/datasources:/etc/grafana/provisioning/datasources
    depends_on:
      - prometheus
    networks:
      - sra-network

volumes:
  postgres-data:
    driver: local
  redis-data:
    driver: local
  prometheus-data:
    driver: local
  grafana-data:
    driver: local

networks:
  sra-network:
    driver: bridge
```

### 2. Environment Configuration

```bash
# .env.production
DB_PASSWORD=your_secure_database_password
REDIS_PASSWORD=your_secure_redis_password
SRA_API_KEY=your_secure_api_key
GRAFANA_PASSWORD=your_secure_grafana_password
```

### 3. Deploy Stack

```bash
# Load environment variables
export $(cat .env.production | xargs)

# Deploy
docker-compose -f docker-compose.prod.yml up -d

# Check status
docker-compose -f docker-compose.prod.yml ps

# View logs
docker-compose -f docker-compose.prod.yml logs -f sra-engine
```

---

## Kubernetes Deployment

### 1. Namespace Setup

```bash
kubectl create namespace sra-engine
kubectl config set-context --current --namespace=sra-engine
```

### 2. Secrets Management

```bash
# Create secrets
kubectl create secret generic sra-secrets \
  --from-literal=api-key=$(openssl rand -base64 32) \
  --from-literal=db-password=$(openssl rand -base64 32) \
  --from-literal=redis-password=$(openssl rand -base64 32) \
  -n sra-engine

# Verify
kubectl get secrets -n sra-engine
```

### 3. ConfigMap

```yaml
# configmap.yaml
apiVersion: v1
kind: ConfigMap
metadata:
  name: sra-config
  namespace: sra-engine
data:
  engine.toml: |
    init_cs = 0.4
    cs_min = 0.05
    cs_max = 0.9
    alpha_cs = 0.05
    beta_error = 0.7
    gamma_var = 0.3
    delta = 0.1
    beta_smooth = 0.2
    alpha_var = 0.85
    cs_mode = "adaptive"
    state_save_interval = 100
  
  noise.toml: |
    sin_freq = 0.1
    sin_amp = 0.2
    gauss_sigma = 0.03
  
  simulation.toml: |
    steps = 1000
    salinity_penalty = 0.05
    base_target_moisture = 0.5
    time_step_hours = 1.0
```

### 4. Deployment

```yaml
# deployment.yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: sra-engine
  namespace: sra-engine
  labels:
    app: sra-engine
    version: v0.2.0
spec:
  replicas: 3
  selector:
    matchLabels:
      app: sra-engine
  strategy:
    type: RollingUpdate
    rollingUpdate:
      maxSurge: 1
      maxUnavailable: 0
  template:
    metadata:
      labels:
        app: sra-engine
        version: v0.2.0
      annotations:
        prometheus.io/scrape: "true"
        prometheus.io/port: "8080"
        prometheus.io/path: "/metrics"
    spec:
      serviceAccountName: sra-engine
      securityContext:
        runAsNonRoot: true
        runAsUser: 1000
        fsGroup: 1000
      containers:
      - name: sra-engine
        image: ghcr.io/yourusername/sra-engine:v0.2.0
        imagePullPolicy: IfNotPresent
        ports:
        - containerPort: 8080
          name: http
          protocol: TCP
        env:
        - name: RUST_LOG
          value: "info"
        - name: SRA_API_KEY
          valueFrom:
            secretKeyRef:
              name: sra-secrets
              key: api-key
        - name: DATABASE_URL
          value: "postgresql://sra:$(DB_PASSWORD)@postgres:5432/sra_engine"
        - name: DB_PASSWORD
          valueFrom:
            secretKeyRef:
              name: sra-secrets
              key: db-password
        volumeMounts:
        - name: config
          mountPath: /app/config
          readOnly: true
        - name: data
          mountPath: /app/data
        - name: snapshots
          mountPath: /app/snapshots
        resources:
          requests:
            cpu: 500m
            memory: 512Mi
          limits:
            cpu: 2000m
            memory: 2Gi
        livenessProbe:
          httpGet:
            path: /health
            port: 8080
          initialDelaySeconds: 15
          periodSeconds: 20
          timeoutSeconds: 5
          failureThreshold: 3
        readinessProbe:
          httpGet:
            path: /health
            port: 8080
          initialDelaySeconds: 5
          periodSeconds: 10
          timeoutSeconds: 3
          failureThreshold: 3
        securityContext:
          allowPrivilegeEscalation: false
          readOnlyRootFilesystem: true
          capabilities:
            drop:
            - ALL
      volumes:
      - name: config
        configMap:
          name: sra-config
      - name: data
        persistentVolumeClaim:
          claimName: sra-data
      - name: snapshots
        persistentVolumeClaim:
          claimName: sra-snapshots
      affinity:
        podAntiAffinity:
          preferredDuringSchedulingIgnoredDuringExecution:
          - weight: 100
            podAffinityTerm:
              labelSelector:
                matchExpressions:
                - key: app
                  operator: In
                  values:
                  - sra-engine
              topologyKey: kubernetes.io/hostname
```

### 5. Service & Ingress

```yaml
# service.yaml
apiVersion: v1
kind: Service
metadata:
  name: sra-engine
  namespace: sra-engine
  labels:
    app: sra-engine
spec:
  type: ClusterIP
  ports:
  - port: 8080
    targetPort: 8080
    protocol: TCP
    name: http
  selector:
    app: sra-engine

---
# ingress.yaml
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: sra-engine
  namespace: sra-engine
  annotations:
    cert-manager.io/cluster-issuer: "letsencrypt-prod"
    nginx.ingress.kubernetes.io/rate-limit: "100"
    nginx.ingress.kubernetes.io/ssl-redirect: "true"
spec:
  ingressClassName: nginx
  tls:
  - hosts:
    - api.sra-engine.example.com
    secretName: sra-engine-tls
  rules:
  - host: api.sra-engine.example.com
    http:
      paths:
      - path: /
        pathType: Prefix
        backend:
          service:
            name: sra-engine
            port:
              number: 8080
```

### 6. Horizontal Pod Autoscaler

```yaml
# hpa.yaml
apiVersion: autoscaling/v2
kind: HorizontalPodAutoscaler
metadata:
  name: sra-engine
  namespace: sra-engine
spec:
  scaleTargetRef:
    apiVersion: apps/v1
    kind: Deployment
    name: sra-engine
  minReplicas: 3
  maxReplicas: 10
  metrics:
  - type: Resource
    resource:
      name: cpu
      target:
        type: Utilization
        averageUtilization: 70
  - type: Resource
    resource:
      name: memory
      target:
        type: Utilization
        averageUtilization: 80
  behavior:
    scaleDown:
      stabilizationWindowSeconds: 300
      policies:
      - type: Percent
        value: 50
        periodSeconds: 60
    scaleUp:
      stabilizationWindowSeconds: 0
      policies:
      - type: Percent
        value: 100
        periodSeconds: 30
      - type: Pods
        value: 2
        periodSeconds: 60
      selectPolicy: Max
```

### 7. Deploy to Kubernetes

```bash
# Apply configurations
kubectl apply -f configmap.yaml
kubectl apply -f deployment.yaml
kubectl apply -f service.yaml
kubectl apply -f ingress.yaml
kubectl apply -f hpa.yaml

# Check rollout status
kubectl rollout status deployment/sra-engine -n sra-engine

# View pods
kubectl get pods -n sra-engine -w

# Check logs
kubectl logs -f deployment/sra-engine -n sra-engine
```

---

## Binary Deployment

### 1. Build Release Binary

```bash
# Build with all features
cargo build --release --features full

# Binary location
ls -lh target/release/sra-engine
```

### 2. Systemd Service

```ini
# /etc/systemd/system/sra-engine.service
[Unit]
Description=SRA Engine - Intelligent Irrigation Control
After=network.target
Wants=network-online.target

[Service]
Type=simple
User=sra
Group=sra
WorkingDirectory=/opt/sra-engine
Environment="RUST_LOG=info"
Environment="CONFIG_DIR=/opt/sra-engine/config"
EnvironmentFile=/opt/sra-engine/.env
ExecStart=/usr/local/bin/sra-engine rest-server --port 8080 --config /opt/sra-engine/config
Restart=always
RestartSec=10
StandardOutput=journal
StandardError=journal
SyslogIdentifier=sra-engine

# Security
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=/opt/sra-engine/logs /opt/sra-engine/data /opt/sra-engine/snapshots

# Resource limits
LimitNOFILE=65536
MemoryLimit=2G
CPUQuota=200%

[Install]
WantedBy=multi-user.target
```

### 3. Install and Start

```bash
# Create user
sudo useradd -r -s /bin/false sra

# Create directories
sudo mkdir -p /opt/sra-engine/{config,logs,data,snapshots}
sudo chown -R sra:sra /opt/sra-engine

# Copy binary
sudo cp target/release/sra-engine /usr/local/bin/
sudo chmod +x /usr/local/bin/sra-engine

# Copy configs
sudo cp config/*.toml /opt/sra-engine/config/
sudo chown -R sra:sra /opt/sra-engine/config

# Enable and start service
sudo systemctl daemon-reload
sudo systemctl enable sra-engine
sudo systemctl start sra-engine

# Check status
sudo systemctl status sra-engine
sudo journalctl -u sra-engine -f
```

---

## Configuration Management

### Environment Variables

```bash
# Production environment variables
export RUST_LOG=info
export RUST_BACKTRACE=0
export SRA_API_KEY=your_secure_key
export DATABASE_URL=postgresql://user:pass@localhost/sra_engine
export REDIS_URL=redis://localhost:6379
export CONFIG_DIR=/opt/sra-engine/config
export LOG_DIR=/opt/sra-engine/logs
export DATA_DIR=/opt/sra-engine/data
export SNAPSHOT_DIR=/opt/sra-engine/snapshots
```

### Configuration Files

Store sensitive values in environment variables, not config files:

```toml
# ❌ BAD: Don't do this
[server]
api_key = "hardcoded-key-12345"

# ✅ GOOD: Reference environment variable
[server]
api_key = "${SRA_API_KEY}"
```

---

## Monitoring & Observability

### Prometheus Metrics

```yaml
# prometheus.yml
global:
  scrape_interval: 15s
  evaluation_interval: 15s

scrape_configs:
  - job_name: 'sra-engine'
    static_configs:
      - targets: ['sra-engine:8080']
    metrics_path: '/metrics'
```

### Grafana Dashboard

Import the pre-built dashboard from `k8s/grafana-dashboard.json` or create custom panels:

**Key Metrics**:
- Request rate and latency
- Error rate
- CPU and memory usage
- Active connections
- Prediction accuracy (RMSE, MAE)
- Water efficiency metrics

### Logging

```toml
# config/logging.toml
[logging]
level = "info"
format = "json"
output = "/opt/sra-engine/logs/app.log"
rotation = "daily"
retention_days = 30
```

### Health Checks

```bash
# Liveness check (is service running?)
curl http://localhost:8080/health

# Readiness check (is service ready to serve traffic?)
curl http://localhost:8080/ready

# Metrics endpoint
curl http://localhost:8080/metrics
```

---

## Security Hardening

### 1. TLS/SSL Configuration

```nginx
# nginx.conf
server {
    listen 443 ssl http2;
    server_name api.sra-engine.example.com;

    ssl_certificate /etc/nginx/ssl/cert.pem;
    ssl_certificate_key /etc/nginx/ssl/key.pem;
    ssl_protocols TLSv1.3 TLSv1.2;
    ssl_ciphers HIGH:!aNULL:!MD5;
    ssl_prefer_server_ciphers on;

    location / {
        proxy_pass http://sra-engine:8080;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```

### 2. Firewall Rules

```bash
# UFW (Ubuntu)
sudo ufw allow 22/tcp    # SSH
sudo ufw allow 80/tcp    # HTTP
sudo ufw allow 443/tcp   # HTTPS
sudo ufw enable

# iptables
sudo iptables -A INPUT -p tcp --dport 8080 -s 10.0.0.0/8 -j ACCEPT
sudo iptables -A INPUT -p tcp --dport 8080 -j DROP
```

### 3. API Key Rotation

```bash
# Generate new API key
NEW_KEY=$(openssl rand -base64 32)

# Update secret (Kubernetes)
kubectl create secret generic sra-secrets \
  --from-literal=api-key=$NEW_KEY \
  --dry-run=client -o yaml | kubectl apply -f -

# Restart pods to pick up new secret
kubectl rollout restart deployment/sra-engine -n sra-engine
```

---

## Performance Tuning

### 1. Rust Runtime

```bash
# Increase thread pool size
export TOKIO_WORKER_THREADS=8

# Enable runtime optimizations
export RUSTFLAGS="-C target-cpu=native"
```

### 2. Database Connection Pool

```toml
[database]
max_connections = 20
min_connections = 5
connection_timeout_seconds = 30
idle_timeout_seconds = 600
```

### 3. Caching Strategy

```toml
[cache]
enabled = true
ttl_seconds = 300
max_entries = 10000
```

### 4. Rate Limiting

```toml
[server]
rate_limit_requests = 1000
rate_limit_window_seconds = 60
burst_size = 100
```

---

## Backup & Recovery

### 1. Database Backup

```bash
#!/bin/bash
# backup.sh

BACKUP_DIR=/opt/backups/sra-engine
DATE=$(date +%Y%m%d_%H%M%S)

# PostgreSQL backup
pg_dump -U sra sra_engine | gzip > $BACKUP_DIR/db_$DATE.sql.gz

# Retain 30 days
find $BACKUP_DIR -name "db_*.sql.gz" -mtime +30 -delete
```

### 2. State Snapshots

```bash
# Snapshots are automatically saved to /app/snapshots
# Back them up regularly
rsync -av /opt/sra-engine/snapshots/ /backup/snapshots/
```

### 3. Disaster Recovery

```bash
# Restore from backup
gunzip < /backup/db_20250115_120000.sql.gz | psql -U sra sra_engine

# Restore snapshots
rsync -av /backup/snapshots/ /opt/sra-engine/snapshots/

# Restart service
systemctl restart sra-engine
```

---

## Troubleshooting

### Common Issues

#### Service Won't Start

```bash
# Check logs
journalctl -u sra-engine -n 100 --no-pager

# Check permissions
ls -la /opt/sra-engine

# Check ports
sudo netstat -tlnp | grep 8080
```

#### High Memory Usage

```bash
# Check container memory
docker stats sra-engine

# Reduce batch size in config
# Restart service
systemctl restart sra-engine
```

#### Connection Refused

```bash
# Check if service is listening
curl http://localhost:8080/health

# Check firewall
sudo ufw status
sudo iptables -L

# Check DNS
nslookup api.sra-engine.example.com
```

#### Slow Performance

```bash
# Check system resources
htop

# Check database connections
psql -U sra -c "SELECT count(*) FROM pg_stat_activity;"

# Review logs for slow queries
tail -f /opt/sra-engine/logs/app.log | grep "slow"
```

### Debug Mode

```bash
# Enable debug logging
export RUST_LOG=debug
export RUST_BACKTRACE=1

# Restart with debug
systemctl restart sra-engine
journalctl -u sra-engine -f
```

---

## Support & Contact

- **Documentation**: https://github.com/yourusername/sra-engine/docs
- **Issues**: https://github.com/yourusername/sra-engine/issues
- **Security**: security@sra-engine.example.com
- **Community**: Slack/Discord channel

---

**Last Updated**: January 2025  
**Version**: 0.2.0