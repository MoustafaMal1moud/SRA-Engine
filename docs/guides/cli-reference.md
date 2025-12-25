# CLI Usage Guide - SRA Engine v0.2.0

## Table of Contents

- [Server Commands](#server-commands)
- [Unified Server](#unified-server)
- [REST Server](#rest-server)
- [Command Examples](#command-examples)
- [Configuration Options](#configuration-options)

---

## Server Commands

SRA Engine now provides two server commands:

1. **`server`** - Unified server with REST, WebSocket, and GraphQL APIs (NEW ✨)
2. **`rest-server`** - Legacy REST-only server

---

## Unified Server

The **unified server** is the recommended way to run SRA Engine in production. It provides all three API interfaces in a single server instance.

### Basic Usage

```bash
# Start server with all APIs enabled (default)
sra-engine server

# Specify port
sra-engine server --port 8080

# With API authentication
sra-engine server --api-keys "key1,key2,key3"
```

### Full Command Syntax

```bash
sra-engine server [OPTIONS]

Options:
  -p, --port <PORT>
      Server port [default: 8080]

  --api-keys <API_KEYS>
      Comma-separated list of API keys for authentication

  --max-requests-per-minute <MAX_REQUESTS_PER_MINUTE>
      Rate limit: requests per minute [default: 100]

  --max-requests-per-hour <MAX_REQUESTS_PER_HOUR>
      Rate limit: requests per hour [default: 5000]

  --enable-rest <ENABLE_REST>
      Enable REST API [default: true]

  --enable-websocket <ENABLE_WEBSOCKET>
      Enable WebSocket API [default: true]

  --enable-graphql <ENABLE_GRAPHQL>
      Enable GraphQL API [default: true]

  -c, --config <CONFIG>
      Path to configuration file

  -v, --verbose
      Enable verbose logging

  --no-color
      Disable colored output

  -h, --help
      Print help
```

### Build Requirements

You must build with the appropriate features:

```bash
# All APIs
cargo build --release --features full

# REST + WebSocket only
cargo build --release --features "server,websocket"

# REST + GraphQL only
cargo build --release --features "server,graphql"

# WebSocket + GraphQL only
cargo build --release --features "websocket,graphql"
```

---

## REST Server

The legacy **REST-only server** is still available for backward compatibility.

### Usage

```bash
sra-engine rest-server [OPTIONS]

Options:
  -p, --port <PORT>
      Server port [default: 8080]

  --api-keys <API_KEYS>
      Comma-separated list of API keys

  --max-requests-per-minute <MAX_REQUESTS_PER_MINUTE>
      Rate limit: requests per minute [default: 60]

  --max-requests-per-hour <MAX_REQUESTS_PER_HOUR>
      Rate limit: requests per hour [default: 1000]
```

---

## Command Examples

### Example 1: Development Server (All APIs, No Auth)

```bash
sra-engine server --port 8080
```

Output:
```
🚀 SRA Engine Unified Server
════════════════════════════════════════════════════════════
  Starting Unified Server...
════════════════════════════════════════════════════════════

  📡 REST API:    http://localhost:8080/api/v1/rest
  🔌 WebSocket:   ws://localhost:8080/api/v1/ws
  📊 GraphQL:     http://localhost:8080/api/v1/graphql
  🎮 Playground:  http://localhost:8080/api/v1/graphql

  Press Ctrl+C to stop the server
════════════════════════════════════════════════════════════
```

### Example 2: Production Server with Authentication

```bash
sra-engine server \
  --port 8080 \
  --api-keys "prod-key-1,prod-key-2,prod-key-3" \
  --max-requests-per-minute 200 \
  --max-requests-per-hour 10000
```

### Example 3: REST + WebSocket Only

```bash
sra-engine server \
  --port 8080 \
  --enable-rest true \
  --enable-websocket true \
  --enable-graphql false
```

### Example 4: GraphQL Only

```bash
sra-engine server \
  --port 8080 \
  --enable-rest false \
  --enable-websocket false \
  --enable-graphql true
```

### Example 5: With Custom Configuration

```bash
sra-engine server \
  --port 8080 \
  --config ./config/production.toml \
  --api-keys "secure-key" \
  --verbose
```

### Example 6: Testing WebSocket Locally

```bash
# Terminal 1: Start server
sra-engine server --port 8080

# Terminal 2: Run WebSocket example client
cargo run --example websocket_client --features websocket
```

### Example 7: Testing GraphQL with Playground

```bash
# Start server
sra-engine server --port 8080

# Open browser to:
# http://localhost:8080/api/v1/graphql
```

### Example 8: Docker Deployment

```bash
# Build Docker image
docker build -t sra-engine:latest .

# Run with unified server
docker run -d \
  -p 8080:8080 \
  -e API_KEYS="your-secret-key" \
  -e ENABLE_REST=true \
  -e ENABLE_WEBSOCKET=true \
  -e ENABLE_GRAPHQL=true \
  sra-engine:latest \
  server --port 8080
```

---

## Configuration Options

### Rate Limiting

Control API usage with rate limits:

```bash
# Conservative limits
sra-engine server \
  --max-requests-per-minute 60 \
  --max-requests-per-hour 1000

# Liberal limits (high-traffic)
sra-engine server \
  --max-requests-per-minute 500 \
  --max-requests-per-hour 50000
```

### Security

**API Keys:**

```bash
# Single key
sra-engine server --api-keys "my-secret-key"

# Multiple keys (comma-separated)
sra-engine server --api-keys "key1,key2,key3"

# No authentication (development only!)
sra-engine server
```

**Important:** Always use API keys in production!

### Logging

```bash
# Info-level logging (default)
sra-engine server

# Debug logging
sra-engine server --verbose

# No color (for log files)
sra-engine server --no-color
```

### Engine Configuration

Use a custom configuration file to tune the SRA engine:

```bash
sra-engine server --config ./my-config.toml
```

Example `my-config.toml`:

```toml
target_moisture = 65.0
cs_method = "Adaptive"
adaptive = true
learning_rate = 0.08
moisture_weight = 0.5
npk_weight = 0.3
salinity_weight = 0.2
```

---

## API Access After Starting

Once the server is running, access the APIs:

### REST API

```bash
# Health check
curl http://localhost:8080/api/v1/rest/health

# Prediction
curl -X POST http://localhost:8080/api/v1/rest/predict \
  -H "Content-Type: application/json" \
  -H "X-API-Key: your-key" \
  -d '{"salinity": 1.5, "n": 2.0, "p": 1.5, "k": 3.0, "soil_type": "loamy"}'
```

### WebSocket

```javascript
const ws = new WebSocket('ws://localhost:8080/api/v1/ws');
ws.onopen = () => {
  ws.send(JSON.stringify({
    type: 'Subscribe',
    data: { topics: ['predictions'] }
  }));
};
```

### GraphQL

```bash
# Via cURL
curl -X POST http://localhost:8080/api/v1/graphql \
  -H "Content-Type: application/json" \
  -d '{"query": "{ health { status version } }"}'

# Via Browser
# Open: http://localhost:8080/api/v1/graphql
```

---

## Troubleshooting

### Server won't start

**Error:** `Address already in use`

**Solution:** Change the port
```bash
sra-engine server --port 8081
```

### API not available

**Error:** `404 Not Found` on `/api/v1/graphql`

**Solution:** Build with required features
```bash
cargo build --release --features "server,graphql"
```

### Authentication failing

**Error:** `401 Unauthorized`

**Solution:** Include API key in requests
```bash
# REST
curl -H "X-API-Key: your-key" http://localhost:8080/api/v1/rest/health

# WebSocket
ws://localhost:8080/api/v1/ws?api_key=your-key

# GraphQL
curl -H "X-API-Key: your-key" -X POST http://localhost:8080/api/v1/graphql
```

### Rate limit exceeded

**Error:** `429 Too Many Requests`

**Solution:** Increase limits or wait
```bash
sra-engine server --max-requests-per-minute 1000
```

---

## Quick Reference

| Command | Description | Features Required |
|---------|-------------|-------------------|
| `sra-engine server` | All APIs | `full` or `server,websocket,graphql` |
| `sra-engine server --enable-websocket false` | REST + GraphQL | `server,graphql` |
| `sra-engine server --enable-graphql false` | REST + WebSocket | `server,websocket` |
| `sra-engine rest-server` | REST only | `server` |

---

## Environment Variables

You can also use environment variables (useful for Docker):

```bash
# Set environment variables
export SRA_PORT=8080
export SRA_API_KEYS="key1,key2"
export SRA_ENABLE_REST=true
export SRA_ENABLE_WEBSOCKET=true
export SRA_ENABLE_GRAPHQL=true

# Run server
sra-engine server
```

---

## Next Steps

1. **Start the server**: `sra-engine server`
2. **Explore APIs**: See [API_DOCS.md](API_DOCS.md)
3. **Try examples**: Check `examples/` directory
4. **Build dashboards**: Use WebSocket for real-time updates
5. **Deploy**: See Docker/Kubernetes guides in main README

---

**For More Information:**
- [API Documentation](API_DOCS.md)
- [Quick Start Guide](QUICKSTART_REALTIME.md)
- [Feature Summary](FEATURE_SUMMARY.md)
- [Implementation Notes](IMPLEMENTATION_NOTES.md)

---

**Version:** 0.2.0  
**Last Updated:** January 2024