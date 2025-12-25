# SRA Engine REST API - Quick Start Guide

## 🚀 Get Started in 5 Minutes

This guide will help you get the SRA Engine REST API up and running for IoT irrigation devices.

---

## Step 1: Build the Server

First, compile the project with server support:

```bash
# Build with server feature
cargo build --release --features server

# Or build with all features
cargo build --release --features full
```

The binary will be located at: `target/release/sra-engine.exe` (Windows) or `target/release/sra-engine` (Linux/Mac)

---

## Step 2: Generate API Keys (Production)

For production use, generate secure API keys:

```bash
# Windows (PowerShell)
[Convert]::ToBase64String([System.Security.Cryptography.RandomNumberGenerator]::GetBytes(32))

# Linux/Mac
openssl rand -base64 32
```

Save these keys securely!

---

## Step 3: Start the Server

### Development Mode (No Authentication)

```bash
sra-engine rest-server --port 8080
```

### Production Mode (With Authentication)

```bash
sra-engine rest-server --port 8080 --api-keys "key1,key2,key3"
```

### With Custom Rate Limits

```bash
sra-engine rest-server \
  --port 8080 \
  --api-keys "your-secret-key" \
  --max-requests-per-minute 60 \
  --max-requests-per-hour 1000
```

You should see:

```
🚀 SRA Engine REST API starting on http://0.0.0.0:8080
📋 API Version: v1
🔐 Authentication: Enabled
⚡ Rate Limiting: 60req/min, 1000req/hour

📡 Available Endpoints:
   GET  /api/v1/health      - Health check & system status
   POST /api/v1/predict     - Single prediction (optimized for IoT)
   POST /api/v1/batch       - Batch predictions
   ...
✅ Server ready to accept connections
```

---

## Step 4: Test the API

### Using cURL (Windows PowerShell)

```powershell
# Health check (no auth required)
curl http://localhost:8080/api/v1/health

# Single prediction
$body = @{
    salinity = 2.5
    n = 50.0
    p = 30.0
    k = 40.0
    soil_type = "loamy"
    temperature = 25.0
    humidity = 60.0
    moisture = 45.0
} | ConvertTo-Json

curl -Method POST `
  -Uri "http://localhost:8080/api/v1/predict" `
  -Headers @{"Content-Type"="application/json"; "X-API-Key"="your-key"} `
  -Body $body
```

### Using cURL (Linux/Mac)

```bash
# Health check
curl http://localhost:8080/api/v1/health

# Single prediction
curl -X POST http://localhost:8080/api/v1/predict \
  -H "Content-Type: application/json" \
  -H "X-API-Key: your-secret-key" \
  -H "X-Device-ID: sensor-001" \
  -d '{
    "salinity": 2.5,
    "n": 50.0,
    "p": 30.0,
    "k": 40.0,
    "soil_type": "loamy",
    "temperature": 25.0,
    "humidity": 60.0,
    "moisture": 45.0
  }'
```

### Using Python

```python
import requests

response = requests.post(
    "http://localhost:8080/api/v1/predict",
    headers={
        "Content-Type": "application/json",
        "X-API-Key": "your-secret-key",
        "X-Device-ID": "sensor-001"
    },
    json={
        "salinity": 2.5,
        "n": 50.0,
        "p": 30.0,
        "k": 40.0,
        "soil_type": "loamy",
        "temperature": 25.0,
        "humidity": 60.0,
        "moisture": 45.0
    }
)

if response.status_code == 200:
    data = response.json()
    print(f"Water needed: {data['water_needed']:.2f} L/m²")
    print(f"Recommendation: {data['recommendation']}")
```

### Using Test Scripts

```bash
# Bash test script
cd examples
./test_api.sh http://localhost:8080 your-secret-key

# Python client (with examples)
python examples/iot_client.py --api-url http://localhost:8080 --api-key your-secret-key

# Continuous monitoring mode
python examples/iot_client.py --continuous --interval 60
```

---

## Expected Response

```json
{
  "water_needed": 12.5,
  "cs": 0.342,
  "n_component": 8.2,
  "r_component": 4.3,
  "target_moisture": 65.0,
  "error": 0.15,
  "variance": 0.08,
  "confidence": "high",
  "confidence_score": 0.9,
  "recommendation": "Moderate irrigation recommended: 12.5L/m². Schedule watering within 2-4 hours.",
  "timestamp": "2024-01-15T10:30:00Z",
  "device_id": "sensor-001",
  "field_id": null
}
```

---

## Common Endpoints

### 1. Health Check
**No authentication required**

```bash
GET /api/v1/health
```

Response:
```json
{
  "status": "healthy",
  "version": "0.2.0",
  "uptime_seconds": 3600,
  "total_predictions": 1234,
  "success_rate": 99.2,
  "avg_response_time_ms": 45.3
}
```

### 2. Single Prediction
**Authentication required (if configured)**

```bash
POST /api/v1/predict
Content-Type: application/json
X-API-Key: your-secret-key
X-Device-ID: sensor-001

{
  "salinity": 2.5,
  "n": 50.0,
  "p": 30.0,
  "k": 40.0,
  "soil_type": "loamy",
  "temperature": 25.0,
  "humidity": 60.0,
  "moisture": 45.0
}
```

### 3. Batch Prediction
**Process up to 100 readings at once**

```bash
POST /api/v1/batch
Content-Type: application/json
X-API-Key: your-secret-key

{
  "readings": [
    { "salinity": 2.5, "n": 50.0, ... },
    { "salinity": 3.0, "n": 45.0, ... }
  ],
  "stop_on_error": false
}
```

### 4. Validate Data
**Test sensor data without prediction**

```bash
POST /api/v1/validate
Content-Type: application/json
X-API-Key: your-secret-key

{
  "salinity": 2.5,
  "n": 50.0,
  ...
}
```

Returns `200 OK` if valid, `400 Bad Request` if invalid.

### 5. System Metrics
**Get performance statistics**

```bash
GET /api/v1/metrics
X-API-Key: your-secret-key
```

---

## Input Parameters

| Parameter | Type | Range | Unit | Required |
|-----------|------|-------|------|----------|
| salinity | float | 0-20 | dS/m | ✅ |
| n | float | 0-1000 | ppm | ✅ |
| p | float | 0-1000 | ppm | ✅ |
| k | float | 0-1000 | ppm | ✅ |
| soil_type | string | - | - | ✅ |
| temperature | float | -20 to 60 | °C | ✅ |
| humidity | float | 0-100 | % | ✅ |
| moisture | float | 0-100 | % | ✅ |
| device_id | string | - | - | ❌ |
| field_id | string | - | - | ❌ |

**Valid soil types:** `sandy`, `loamy`, `clay`, `silty`, `peaty`, `chalky`

---

## Error Handling

### Rate Limit Exceeded (429)

```json
{
  "error": "Rate limit exceeded: 60 requests per minute allowed",
  "code": "RATE_LIMIT_EXCEEDED",
  "timestamp": "2024-01-15T10:30:00Z"
}
```

**Solution:** Wait and retry with exponential backoff.

### Invalid Parameter (400)

```json
{
  "error": "Temperature out of range: 100.0 (expected -20 to 60°C)",
  "code": "INVALID_PARAMETER",
  "timestamp": "2024-01-15T10:30:00Z"
}
```

**Solution:** Validate sensor readings before sending.

### Unauthorized (401)

**Solution:** Check API key is correct and included in headers.

---

## IoT Device Integration

### Arduino/ESP32

```cpp
#include <WiFi.h>
#include <HTTPClient.h>
#include <ArduinoJson.h>

const char* API_URL = "http://192.168.1.100:8080/api/v1/predict";
const char* API_KEY = "your-secret-key";

void requestIrrigation() {
    HTTPClient http;
    http.begin(API_URL);
    http.addHeader("Content-Type", "application/json");
    http.addHeader("X-API-Key", API_KEY);
    http.addHeader("X-Device-ID", "esp32-001");
    
    StaticJsonDocument<512> doc;
    doc["salinity"] = 2.5;
    doc["n"] = 50.0;
    doc["p"] = 30.0;
    doc["k"] = 40.0;
    doc["soil_type"] = "loamy";
    doc["temperature"] = 25.0;
    doc["humidity"] = 60.0;
    doc["moisture"] = 45.0;
    
    String requestBody;
    serializeJson(doc, requestBody);
    
    int httpCode = http.POST(requestBody);
    
    if (httpCode == HTTP_CODE_OK) {
        String payload = http.getString();
        StaticJsonDocument<1024> response;
        deserializeJson(response, payload);
        
        float waterNeeded = response["water_needed"];
        Serial.printf("Water: %.2f L/m²\n", waterNeeded);
    }
    
    http.end();
}
```

### Raspberry Pi

```python
import requests
import time

API_URL = "http://192.168.1.100:8080/api/v1/predict"
API_KEY = "your-secret-key"

while True:
    # Read sensors
    sensor_data = {
        "salinity": read_salinity(),
        "n": read_nitrogen(),
        "p": read_phosphorus(),
        "k": read_potassium(),
        "soil_type": "loamy",
        "temperature": read_temperature(),
        "humidity": read_humidity(),
        "moisture": read_moisture()
    }
    
    # Get recommendation
    response = requests.post(
        API_URL,
        headers={
            "Content-Type": "application/json",
            "X-API-Key": API_KEY,
            "X-Device-ID": "raspi-001"
        },
        json=sensor_data,
        timeout=10
    )
    
    if response.status_code == 200:
        data = response.json()
        if data["water_needed"] > 5.0:
            activate_irrigation(data["water_needed"])
    
    time.sleep(300)  # 5 minutes
```

---

## Configuration Files

The server reads configuration from:
- `config/engine_config.toml` - Engine parameters
- `config/noise_config.toml` - Noise configuration
- `config/simulation_config.toml` - Simulation settings

Default configurations are used if files don't exist.

---

## Production Deployment

### Using Systemd (Linux)

Create `/etc/systemd/system/sra-engine.service`:

```ini
[Unit]
Description=SRA Engine IoT Irrigation API
After=network-online.target

[Service]
Type=simple
User=sra
WorkingDirectory=/opt/sra-engine
ExecStart=/usr/local/bin/sra-engine rest-server --port 8080 --api-keys "${API_KEYS}"
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

Enable and start:
```bash
sudo systemctl enable sra-engine
sudo systemctl start sra-engine
```

### Using Docker

```dockerfile
FROM rust:1.75-slim as builder
WORKDIR /app
COPY . .
RUN cargo build --release --features server

FROM debian:bookworm-slim
COPY --from=builder /app/target/release/sra-engine /usr/local/bin/
EXPOSE 8080
CMD ["sra-engine", "rest-server", "--port", "8080"]
```

Build and run:
```bash
docker build -t sra-engine .
docker run -d -p 8080:8080 --name sra-engine sra-engine
```

---

## Troubleshooting

### Server won't start

```bash
# Check if feature is enabled
cargo build --features server

# Check port availability
netstat -ano | findstr :8080  # Windows
lsof -i :8080                 # Linux/Mac
```

### Connection refused

```bash
# Check if server is running
curl http://localhost:8080/health

# Check firewall
# Windows: Allow port 8080 in Windows Firewall
# Linux: sudo ufw allow 8080
```

### High memory usage

Adjust rate limits to reduce load:
```bash
sra-engine rest-server --max-requests-per-minute 30
```

---

## Next Steps

1. **Read Full Documentation:** [REST_API.md](REST_API.md)
2. **Deployment Guide:** [DEPLOYMENT.md](DEPLOYMENT.md)
3. **Examples:** Check `examples/` directory
4. **Security:** Enable HTTPS with reverse proxy (nginx/caddy)
5. **Monitoring:** Set up health check monitoring
6. **Scaling:** Deploy multiple instances with load balancer

---

## Support

- **Documentation:** See docs in repository
- **Examples:** `examples/` directory
- **Issues:** GitHub Issues
- **Testing:** Use `examples/test_api.sh` or `examples/iot_client.py`

---

## Quick Reference

**Start Server:**
```bash
sra-engine rest-server --port 8080 --api-keys "your-key"
```

**Test Health:**
```bash
curl http://localhost:8080/api/v1/health
```

**Get Prediction:**
```bash
curl -X POST http://localhost:8080/api/v1/predict \
  -H "Content-Type: application/json" \
  -H "X-API-Key: your-key" \
  -d '{"salinity":2.5,"n":50,"p":30,"k":40,"soil_type":"loamy","temperature":25,"humidity":60,"moisture":45}'
```

**Run Tests:**
```bash
./examples/test_api.sh http://localhost:8080 your-key
python examples/iot_client.py --api-url http://localhost:8080 --api-key your-key
```

---

**Ready to revolutionize irrigation with AI! 🌱💧🚀**