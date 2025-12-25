# SRA Engine IoT Examples

This directory contains example scripts and code demonstrating how to integrate IoT devices with the SRA Engine REST API for intelligent irrigation management.

## Contents

- **iot_client.py** - Python client library and examples
- **test_api.sh** - Bash script for quick API testing
- **arduino_example.ino** - Arduino/ESP32 integration example (coming soon)
- **raspberry_pi/** - Raspberry Pi examples (coming soon)

## Quick Start

### 1. Start the API Server

First, start the SRA Engine REST API server:

```bash
# Development mode (no authentication)
sra-engine rest-server --port 8080

# Production mode (with authentication)
sra-engine rest-server --port 8080 --api-keys "your-secret-key"
```

### 2. Test the API

Using the bash test script:

```bash
# Make script executable
chmod +x test_api.sh

# Run tests (no auth)
./test_api.sh http://localhost:8080

# Run tests (with auth)
./test_api.sh http://localhost:8080 your-secret-key
```

### 3. Use the Python Client

```bash
# Install dependencies
pip install requests

# Run all examples
python iot_client.py --api-url http://localhost:8080

# Run with authentication
python iot_client.py --api-url http://localhost:8080 --api-key your-secret-key

# Continuous monitoring mode (like a real IoT device)
python iot_client.py --continuous --interval 60

# Verbose logging
python iot_client.py --verbose
```

## Python Client Examples

### Basic Usage

```python
from iot_client import SRAIoTClient

# Create client
client = SRAIoTClient(
    api_url="http://localhost:8080",
    api_key="your-secret-key",
    device_id="sensor-001"
)

# Get water recommendation
result = client.predict(
    salinity=2.5,
    n=50.0,
    p=30.0,
    k=40.0,
    soil_type="loamy",
    temperature=25.0,
    humidity=60.0,
    moisture=45.0,
    field_id="field-A"
)

if result:
    print(f"Water needed: {result['water_needed']:.2f} L/m²")
    print(f"Recommendation: {result['recommendation']}")
```

### Batch Predictions

```python
readings = [
    {
        "salinity": 2.5,
        "n": 50.0,
        "p": 30.0,
        "k": 40.0,
        "soil_type": "loamy",
        "temperature": 25.0,
        "humidity": 60.0,
        "moisture": 45.0,
        "device_id": "sensor-001"
    },
    {
        "salinity": 3.0,
        "n": 45.0,
        "p": 35.0,
        "k": 38.0,
        "soil_type": "sandy",
        "temperature": 27.0,
        "humidity": 55.0,
        "moisture": 40.0,
        "device_id": "sensor-002"
    }
]

result = client.batch_predict(readings)
print(f"Processed {result['successful']}/{result['total']} readings")
```

### Continuous Monitoring

```python
import time

while True:
    # Read sensors (example values)
    sensor_data = read_sensors()  # Your sensor reading function
    
    # Get recommendation
    result = client.predict(**sensor_data)
    
    if result and result['water_needed'] > 5.0:
        # Activate irrigation
        activate_irrigation(result['water_needed'])
    
    # Wait before next check
    time.sleep(300)  # 5 minutes
```

## Arduino/ESP32 Example

Example code for ESP32-based IoT devices:

```cpp
#include <WiFi.h>
#include <HTTPClient.h>
#include <ArduinoJson.h>

const char* WIFI_SSID = "your-wifi-ssid";
const char* WIFI_PASSWORD = "your-wifi-password";
const char* API_URL = "http://192.168.1.100:8080/api/v1/predict";
const char* API_KEY = "your-secret-key";
const char* DEVICE_ID = "esp32-001";

void setup() {
    Serial.begin(115200);
    WiFi.begin(WIFI_SSID, WIFI_PASSWORD);
    
    while (WiFi.status() != WL_CONNECTED) {
        delay(500);
        Serial.print(".");
    }
    Serial.println("\nWiFi connected");
}

void loop() {
    // Read sensors
    float salinity = readSalinity();
    float nitrogen = readNitrogen();
    float phosphorus = readPhosphorus();
    float potassium = readPotassium();
    float temperature = readTemperature();
    float humidity = readHumidity();
    float moisture = readMoisture();
    
    // Make API request
    HTTPClient http;
    http.begin(API_URL);
    http.addHeader("Content-Type", "application/json");
    http.addHeader("X-API-Key", API_KEY);
    http.addHeader("X-Device-ID", DEVICE_ID);
    
    StaticJsonDocument<512> doc;
    doc["salinity"] = salinity;
    doc["n"] = nitrogen;
    doc["p"] = phosphorus;
    doc["k"] = potassium;
    doc["soil_type"] = "loamy";
    doc["temperature"] = temperature;
    doc["humidity"] = humidity;
    doc["moisture"] = moisture;
    doc["device_id"] = DEVICE_ID;
    
    String requestBody;
    serializeJson(doc, requestBody);
    
    int httpCode = http.POST(requestBody);
    
    if (httpCode == HTTP_CODE_OK) {
        String payload = http.getString();
        StaticJsonDocument<1024> response;
        deserializeJson(response, payload);
        
        float waterNeeded = response["water_needed"];
        String recommendation = response["recommendation"];
        
        Serial.printf("Water needed: %.2f L/m²\n", waterNeeded);
        Serial.println(recommendation);
        
        // Activate irrigation if needed
        if (waterNeeded > 5.0) {
            activateIrrigation(waterNeeded);
        }
    } else {
        Serial.printf("HTTP Error: %d\n", httpCode);
    }
    
    http.end();
    
    // Wait 5 minutes before next check
    delay(300000);
}
```

## Raspberry Pi Example

Full Raspberry Pi irrigation system:

```python
#!/usr/bin/env python3
import time
import requests
from gpiozero import OutputDevice
from datetime import datetime

# Configuration
API_URL = "http://192.168.1.100:8080/api/v1/predict"
API_KEY = "your-secret-key"
DEVICE_ID = "raspi-001"
CHECK_INTERVAL = 300  # 5 minutes

# GPIO pins
VALVE_PIN = 17
PUMP_PIN = 18

# Setup
valve = OutputDevice(VALVE_PIN)
pump = OutputDevice(PUMP_PIN)

def read_sensors():
    """Read sensor values from your sensors"""
    # TODO: Implement sensor reading based on your hardware
    return {
        "salinity": 2.5,
        "n": 50.0,
        "p": 30.0,
        "k": 40.0,
        "soil_type": "loamy",
        "temperature": 25.0,
        "humidity": 60.0,
        "moisture": 45.0,
        "device_id": DEVICE_ID,
        "field_id": "home-garden"
    }

def activate_irrigation(water_needed):
    """Activate irrigation system"""
    # Calculate duration (assuming 2 L/min per m²)
    duration_minutes = water_needed / 2.0
    
    print(f"💧 Activating irrigation for {duration_minutes:.1f} minutes")
    
    pump.on()
    valve.on()
    time.sleep(duration_minutes * 60)
    valve.off()
    pump.off()
    
    print("✓ Irrigation complete")

def main():
    print(f"🌱 Smart Irrigation System - Device: {DEVICE_ID}")
    
    while True:
        try:
            # Read sensors
            sensor_data = read_sensors()
            
            # Request recommendation
            response = requests.post(
                API_URL,
                headers={
                    "Content-Type": "application/json",
                    "X-API-Key": API_KEY,
                    "X-Device-ID": DEVICE_ID
                },
                json=sensor_data,
                timeout=10
            )
            
            if response.status_code == 200:
                data = response.json()
                water_needed = data["water_needed"]
                
                print(f"\n[{datetime.now()}]")
                print(f"Water needed: {water_needed:.2f} L/m²")
                print(f"Confidence: {data['confidence']}")
                print(f"Recommendation: {data['recommendation']}")
                
                if water_needed > 1.0:
                    activate_irrigation(water_needed)
                else:
                    print("✓ No irrigation needed")
            else:
                print(f"❌ API Error: {response.status_code}")
                
        except Exception as e:
            print(f"❌ Error: {e}")
        
        time.sleep(CHECK_INTERVAL)

if __name__ == "__main__":
    main()
```

## API Endpoints Used

### Health Check
```bash
GET /api/v1/health
```

### Single Prediction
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

### Batch Prediction
```bash
POST /api/v1/batch
Content-Type: application/json
X-API-Key: your-secret-key

{
  "readings": [...],
  "stop_on_error": false
}
```

### Metrics
```bash
GET /api/v1/metrics
X-API-Key: your-secret-key
```

## Testing

### Unit Tests
```bash
# Test individual functions
python -m pytest test_iot_client.py
```

### Integration Tests
```bash
# Test against running API
./test_api.sh http://localhost:8080 your-secret-key
```

### Load Testing
```bash
# Using Apache Bench
ab -n 1000 -c 10 -H "X-API-Key: your-key" \
   -p test_data.json \
   -T application/json \
   http://localhost:8080/api/v1/predict

# Using hey
hey -n 1000 -c 10 \
    -H "X-API-Key: your-key" \
    -H "Content-Type: application/json" \
    -d @test_data.json \
    http://localhost:8080/api/v1/predict
```

## Troubleshooting

### Connection Refused
```bash
# Check if server is running
curl http://localhost:8080/health

# Check port availability
netstat -tulpn | grep 8080
```

### Authentication Errors
```bash
# Verify API key is correct
echo $API_KEY

# Test without auth first
curl http://localhost:8080/health
```

### Rate Limiting
```bash
# Check current limits
curl -H "X-API-Key: your-key" http://localhost:8080/api/v1/metrics

# Increase limits when starting server
sra-engine rest-server --max-requests-per-minute 120
```

### Invalid Data
```bash
# Validate data before prediction
curl -X POST http://localhost:8080/api/v1/validate \
  -H "Content-Type: application/json" \
  -d @sensor_data.json
```

## Best Practices

### 1. Error Handling
Always implement retry logic with exponential backoff:
```python
for attempt in range(max_retries):
    try:
        result = client.predict(**sensor_data)
        break
    except Exception as e:
        if attempt < max_retries - 1:
            time.sleep(2 ** attempt)
```

### 2. Rate Limiting
Respect rate limits and implement backoff:
```python
if response.status_code == 429:
    time.sleep(60)  # Wait 1 minute
    retry()
```

### 3. Timeout Configuration
Set appropriate timeouts:
```python
requests.post(url, json=data, timeout=10)
```

### 4. Logging
Log all requests and responses:
```python
logging.info(f"Request: {sensor_data}")
logging.info(f"Response: {result}")
```

### 5. Security
- Never hardcode API keys
- Use environment variables
- Rotate keys regularly
- Use HTTPS in production

```python
import os
API_KEY = os.environ.get('SRA_API_KEY')
```

## Additional Resources

- **Full API Documentation:** See [REST_API.md](../REST_API.md)
- **Deployment Guide:** See [DEPLOYMENT.md](../DEPLOYMENT.md)
- **Main README:** See [README.md](../README.md)
- **GitHub Issues:** Report bugs and request features

## Support

For questions or issues:
1. Check the documentation
2. Review example code
3. Test with the bash script
4. Open a GitHub issue

## License

These examples are provided under the same license as the SRA Engine project (MIT License).

---

**Happy Irrigating! 🌱💧**