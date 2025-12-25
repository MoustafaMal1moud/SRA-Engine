# Security Policy

## Supported Versions

We release security updates for the following versions:

| Version | Supported          |
| ------- | ------------------ |
| 0.2.x   | :white_check_mark: |
| < 0.2.0 | :x:                |

## Reporting a Vulnerability

We take the security of SRA Engine seriously. If you discover a security vulnerability, please follow these steps:

### 1. **Do NOT** Open a Public Issue

Please do not open a public GitHub issue for security vulnerabilities. This helps protect users who may be running vulnerable versions.

### 2. Report Privately

Send your vulnerability report to: **security@sra-engine.example.com**

Include the following information:
- Description of the vulnerability
- Steps to reproduce the issue
- Potential impact
- Suggested fix (if you have one)
- Your contact information

### 3. Response Timeline

- **Initial Response**: Within 48 hours
- **Status Update**: Within 7 days
- **Fix Timeline**: Critical issues within 30 days, others within 90 days

### 4. Disclosure Policy

We follow responsible disclosure practices:
- We will acknowledge your report within 48 hours
- We will provide regular updates on our progress
- Once a fix is available, we will coordinate disclosure timing with you
- We will credit you in our security advisory (unless you prefer to remain anonymous)

## Security Best Practices

### For Users

#### 1. **API Security**

```toml
# config/engine.toml
[server]
require_auth = true
api_key = "your-secure-api-key-here"  # Use environment variables in production
rate_limit_requests = 100
rate_limit_window_seconds = 60
```

**Never hardcode API keys in your configuration files in production!** Use environment variables:

```bash
export SRA_API_KEY="your-secure-key"
```

#### 2. **Network Security**

- Always use HTTPS in production
- Configure firewall rules to restrict access
- Use reverse proxy (nginx/Traefik) for TLS termination
- Enable CORS only for trusted domains

#### 3. **Database Security**

```bash
# Use strong passwords
export DATABASE_URL="postgresql://user:STRONG_PASSWORD@localhost/sra_engine"

# Restrict database access
# In production, use connection pooling and read replicas
```

#### 4. **Container Security**

```dockerfile
# Our Docker images run as non-root user by default
USER sra  # UID 1000

# Scan images regularly
docker scan sra-engine:latest
```

#### 5. **Input Validation**

The engine validates all inputs, but you should also:
- Sanitize sensor data before sending to the API
- Validate configuration files before loading
- Use type-safe clients when available

### For Developers

#### 1. **Dependency Management**

```bash
# Regularly audit dependencies
cargo audit

# Update dependencies
cargo update

# Check for outdated crates
cargo outdated
```

#### 2. **Code Security**

- All user inputs are validated and sanitized
- SQL injection protection via parameterized queries (sqlx)
- No `unsafe` blocks in production code paths
- Comprehensive error handling (no panics in production)

#### 3. **Secrets Management**

```rust
// ✅ Good: Load from environment
let api_key = env::var("SRA_API_KEY")
    .expect("SRA_API_KEY must be set");

// ❌ Bad: Hardcoded secrets
let api_key = "sk-1234567890abcdef";  // NEVER DO THIS
```

#### 4. **Rate Limiting**

All API endpoints are rate-limited by default:
- 100 requests per minute per IP (configurable)
- WebSocket connections: 10 per IP
- Configurable burst allowance

#### 5. **Authentication & Authorization**

```rust
// API key authentication is enforced
#[derive(Debug)]
pub struct ApiKeyAuth {
    pub key: String,
}

// Implement role-based access control if needed
pub enum Role {
    Admin,
    Operator,
    Viewer,
}
```

## Known Security Considerations

### 1. **Transitive Dependencies**

As of v0.2.0, there is a known medium-severity vulnerability in a transitive dependency (`rsa` crate via `sqlx-mysql`). 

**Impact**: This only affects MySQL connections. Since SRA Engine uses PostgreSQL and SQLite, and the vulnerable code path is not executed, the practical risk is minimal.

**Mitigation**: We are monitoring for upstream fixes and will update once available. If you must use MySQL, ensure your deployment is not exposed to timing attack vectors.

### 2. **Machine Learning Model Security**

- ML models can be susceptible to adversarial inputs
- We implement input validation and anomaly detection
- Monitor model predictions for unusual behavior
- Consider implementing model versioning and rollback

### 3. **WebSocket Security**

- WebSocket connections are authenticated via API key
- Connection limits prevent DoS attacks
- Message size limits prevent memory exhaustion
- Heartbeat mechanism detects stale connections

## Security Features

### Built-in Security Measures

#### 1. **Input Validation**

```rust
// All API inputs are validated
pub fn validate_soil_reading(reading: &SoilReading) -> Result<()> {
    if reading.moisture < 0.0 || reading.moisture > 100.0 {
        return Err(SraError::InvalidParameter("Moisture out of range".into()));
    }
    // ... more validations
}
```

#### 2. **Error Handling**

- No sensitive information in error messages
- Structured logging with configurable levels
- Panic-free operation (all errors are handled)

#### 3. **Memory Safety**

- Written in Rust (memory-safe by design)
- No buffer overflows or use-after-free bugs
- Thread-safe concurrency primitives

#### 4. **Cryptographic Operations**

- TLS 1.3 for all network communications
- Secure random number generation (ring/rustls)
- No weak cryptographic algorithms

## Compliance

### Data Privacy

SRA Engine processes agricultural data, which may be subject to:
- **GDPR** (EU): If processing data of EU citizens
- **CCPA** (California): If processing data of California residents
- **Agricultural Data Transparency** guidelines

**We do not**:
- Collect telemetry or analytics by default
- Store user data without explicit configuration
- Share data with third parties

**You are responsible for**:
- Ensuring compliance with applicable regulations
- Implementing proper data retention policies
- Securing backups and archives

### Audit Trails

Enable comprehensive logging for compliance:

```toml
[logging]
level = "info"
format = "json"
output = "/var/log/sra-engine/audit.log"
include_timestamps = true
include_request_ids = true
```

## Security Updates

We release security updates as soon as possible after discovering vulnerabilities:

1. **Critical**: Immediate patch release (0.2.x)
2. **High**: Patch within 1 week
3. **Medium**: Patch within 1 month
4. **Low**: Scheduled for next minor version

Subscribe to security announcements:
- GitHub Security Advisories: Watch this repository
- Email: security-announce@sra-engine.example.com
- RSS: https://github.com/yourusername/sra-engine/security/advisories

## Security Checklist for Production

- [ ] All secrets stored in environment variables or secret manager
- [ ] HTTPS/TLS enabled for all endpoints
- [ ] API authentication enabled
- [ ] Rate limiting configured appropriately
- [ ] Database connections use SSL/TLS
- [ ] Firewall rules restrict access to necessary ports only
- [ ] Container images scanned for vulnerabilities
- [ ] Regular dependency audits scheduled
- [ ] Logging and monitoring configured
- [ ] Incident response plan documented
- [ ] Backups encrypted and tested
- [ ] Access control and least privilege principle enforced

## Bug Bounty Program

We are considering implementing a bug bounty program. Stay tuned for updates!

## Security Hall of Fame

We would like to thank the following individuals for responsibly disclosing security issues:

_No reports yet - help us get started!_

---

**Last Updated**: January 2025  
**Version**: 0.2.0

For questions about this policy, contact: security@sra-engine.example.com