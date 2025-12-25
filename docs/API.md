# API Documentation

Complete API reference for SRA Engine v0.2.0

---

## Table of Contents

- [Overview](#overview)
- [Authentication](#authentication)
- [REST API](#rest-api)
- [WebSocket API](#websocket-api)
- [GraphQL API](#graphql-api)
- [Error Handling](#error-handling)
- [Rate Limiting](#rate-limiting)
- [Examples](#examples)

---

## Overview

SRA Engine provides three API interfaces:

| API Type | Use Case | Real-time | Query Flexibility |
|----------|----------|-----------|-------------------|
| REST | Standard CRUD operations | No | Low |
| WebSocket | Real-time streaming data | Yes | Low |
| GraphQL | Complex queries | No | High |

**Base URLs**:
- REST: `http://localhost:8080/api/v1`
- WebSocket: `ws://localhost:8080/ws`
- GraphQL: `http://localhost:8080/graphql`

---

## Authentication

All API endpoints require authentication via API key.

### API Key Header

```http
Authorization: Bearer YOUR_API_KEY
```

### Example

```bash
curl -H "Authorization: Bearer sk-1234567890abcdef" \
     http://localhost:8080/api/v1/health
```

### Obtaining an API Key

```bash
# Generate secure API key
openssl rand -base64 32

# Set in environment
export SRA_API_KEY="your-generated-key"

# Configure in server
# Add to config/engine.toml or pass as environment variable
```

---

## REST API

### Health & Status

#### GET /health

Check if the service is running.

**Response**:
```json
{
  "status": "healthy",
  "version": "0.2.0",
  "uptime_seconds": 3600,
  "timestamp": "2025-01-15T12:00:00Z"
}
```

**Status Codes**:
- `200 OK`: Service is healthy
- `503 Service Unavailable`: Service is unhealthy

---

#### GET /metrics

Get system and API metrics.

**Response**:
```json
{
  "system": {
    "cpu_usage_percent": 45.2,
    "memory_used_mb": 512,
    "memory_total_mb": 2048,
    "uptime_seconds": 3600
  },
  "api": {
    "total_requests": 1000,
    "requests_per_second": 10.5,
    "average_latency_ms": 15.3,
    "error_rate": 0.01
  },
  "engine": {
    "predictions_made": 500,
    "average_rmse": 0.025,
    "average_mae": 0.018
  }
}
```

---

### Predictions

#### POST /predict

Make a single prediction for soil moisture.

**Request**:
```json
{
  "moisture": 45.5,
  "nitrogen": 120.0,
  "phosphorus": 80.0,
  "potassium": 150.0,
  "salinity": 2.5,
  "temperature": 25.0,
  "soil_type": "Loamy"
}
```

**Response**:
```json
{
  "water_needed": 15.3,
  "confidence": 0.95,
  "adjusted_moisture": 55.2,
  "timestamp": "2025-01-15T12:00:00Z",
  "recommendation": {
    "action": "irrigate",
    "duration_minutes": 30,
    "priority": "medium"
  }
}
```

**Status Codes**:
- `200 OK`: Prediction successful
- `400 Bad Request`: Invalid input data
- `500 Internal Server Error`: Prediction failed

---

#### POST /predict/batch

Make predictions for multiple soil readings.

**Request**:
```json
{
  "readings": [
    {
      "moisture": 45.5,
      "nitrogen": 120.0,
      "phosphorus": 80.0,
      "potassium": 150.0,
      "salinity": 2.5,
      "temperature": 25.0,
      "soil_type": "Loamy"
    },
    {
      "moisture": 50.0,
      "nitrogen": 110.0,
      "phosphorus": 75.0,
      "potassium": 140.0,
      "salinity": 2.0,
      "temperature": 24.0,
      "soil_type": "Sandy"
    }
  ]
}
```

**Response**:
```json
{
  "results": [
    {
      "water_needed": 15.3,
      "confidence": 0.95,
      "adjusted_moisture": 55.2
    },
    {
      "water_needed": 18.7,
      "confidence": 0.93,
      "adjusted_moisture": 60.1
    }
  ],
  "batch_id": "batch-123456",
  "processed_count": 2,
  "failed_count": 0,
  "timestamp": "2025-01-15T12:00:00Z"
}
```

---

### Configuration

#### GET /config

Get current engine configuration.

**Response**:
```json
{
  "engine": {
    "init_cs": 0.4,
    "cs_min": 0.05,
    "cs_max": 0.9,
    "alpha_cs": 0.05,
    "beta_error": 0.7,
    "gamma_var": 0.3,
    "cs_mode": "adaptive"
  },
  "noise": {
    "sin_freq": 0.1,
    "sin_amp": 0.2,
    "gauss_sigma": 0.03
  },
  "simulation": {
    "steps": 1000,
    "salinity_penalty": 0.05,
    "base_target_moisture": 0.5
  }
}
```

---

#### PUT /config

Update engine configuration (requires admin privileges).

**Request**:
```json
{
  "engine": {
    "init_cs": 0.45,
    "alpha_cs": 0.06
  }
}
```

**Response**:
```json
{
  "success": true,
  "message": "Configuration updated successfully",
  "updated_fields": ["init_cs", "alpha_cs"]
}
```

---

### Advanced Features

#### POST /weather/recommend

Get weather-aware irrigation recommendation.

**Request**:
```json
{
  "location": {
    "latitude": 40.7128,
    "longitude": -74.0060
  },
  "crop_type": "Wheat",
  "growth_stage": "Vegetative",
  "current_moisture": 45.0,
  "field_size_hectares": 10.0
}
```

**Response**:
```json
{
  "recommendation": {
    "water_needed_mm": 15.5,
    "timing": "morning",
    "confidence": 0.92
  },
  "weather_forecast": {
    "precipitation_mm": 5.0,
    "temperature_c": 22.0,
    "humidity_percent": 65.0,
    "next_24h_summary": "Partly cloudy with chance of rain"
  },
  "adjustment": {
    "rain_reduction_mm": 3.0,
    "temperature_factor": 1.1,
    "final_water_needed_mm": 12.5
  }
}
```

---

#### POST /optimize/multi-field

Optimize water distribution across multiple fields.

**Request**:
```json
{
  "fields": [
    {
      "id": "field-1",
      "area_hectares": 10.0,
      "crop_type": "Wheat",
      "priority": "high",
      "current_moisture": 40.0
    },
    {
      "id": "field-2",
      "area_hectares": 8.0,
      "crop_type": "Corn",
      "priority": "medium",
      "current_moisture": 50.0
    }
  ],
  "total_water_available_m3": 500.0,
  "constraints": {
    "max_per_field_m3": 300.0,
    "min_per_field_m3": 50.0
  }
}
```

**Response**:
```json
{
  "allocations": [
    {
      "field_id": "field-1",
      "water_allocated_m3": 320.0,
      "expected_moisture_increase": 15.0,
      "efficiency_score": 0.89
    },
    {
      "field_id": "field-2",
      "water_allocated_m3": 180.0,
      "expected_moisture_increase": 8.5,
      "efficiency_score": 0.85
    }
  ],
  "total_allocated_m3": 500.0,
  "overall_efficiency": 0.87,
  "optimization_time_ms": 45
}
```

---

### Machine Learning

#### POST /ml/train

Train or retrain the ML model with field data.

**Request**:
```json
{
  "training_data": [
    {
      "inputs": {
        "moisture": 45.0,
        "nitrogen": 120.0,
        "phosphorus": 80.0,
        "potassium": 150.0,
        "salinity": 2.5
      },
      "target_moisture": 55.0,
      "actual_water_applied": 15.0
    }
  ],
  "config": {
    "epochs": 100,
    "learning_rate": 0.001,
    "validation_split": 0.2
  }
}
```

**Response**:
```json
{
  "training_id": "train-123456",
  "status": "completed",
  "metrics": {
    "final_loss": 0.0023,
    "validation_rmse": 0.025,
    "validation_mae": 0.018,
    "epochs_completed": 100,
    "training_time_seconds": 45.3
  },
  "model_saved": true,
  "model_path": "/app/models/model_v2.bin"
}
```

---

#### POST /ml/anomaly/detect

Detect anomalies in soil readings.

**Request**:
```json
{
  "reading": {
    "moisture": 45.0,
    "nitrogen": 120.0,
    "phosphorus": 80.0,
    "potassium": 150.0,
    "salinity": 2.5,
    "temperature": 25.0
  },
  "sensitivity": "medium"
}
```

**Response**:
```json
{
  "is_anomaly": false,
  "anomaly_score": 0.15,
  "threshold": 0.75,
  "detected_anomalies": [],
  "suggestions": [
    "Reading is within normal parameters"
  ]
}
```

**If anomaly detected**:
```json
{
  "is_anomaly": true,
  "anomaly_score": 0.92,
  "threshold": 0.75,
  "detected_anomalies": [
    {
      "type": "PhysicalLimit",
      "field": "salinity",
      "value": 15.0,
      "expected_range": [0.0, 10.0],
      "severity": "high"
    }
  ],
  "suggestions": [
    "Salinity level is extremely high. Check sensor calibration.",
    "Consider soil leaching if reading is accurate."
  ]
}
```

---

## WebSocket API

### Connection

```javascript
const ws = new WebSocket('ws://localhost:8080/ws');

// Authenticate
ws.onopen = () => {
  ws.send(JSON.stringify({
    type: 'auth',
    data: { api_key: 'YOUR_API_KEY' }
  }));
};
```

### Message Types

#### Subscribe to Updates

**Client → Server**:
```json
{
  "type": "subscribe",
  "data": {
    "topics": ["predictions", "alerts", "metrics"]
  }
}
```

**Server → Client (Acknowledgment)**:
```json
{
  "type": "subscribed",
  "data": {
    "topics": ["predictions", "alerts", "metrics"],
    "client_id": "client-123456"
  }
}
```

---

#### Soil Reading Stream

**Client → Server**:
```json
{
  "type": "soil_reading",
  "data": {
    "moisture": 45.5,
    "nitrogen": 120.0,
    "phosphorus": 80.0,
    "potassium": 150.0,
    "salinity": 2.5,
    "temperature": 25.0
  }
}
```

**Server → Client (Prediction)**:
```json
{
  "type": "prediction",
  "data": {
    "water_needed": 15.3,
    "confidence": 0.95,
    "adjusted_moisture": 55.2,
    "timestamp": "2025-01-15T12:00:00Z"
  }
}
```

---

#### Real-time Alerts

**Server → Client**:
```json
{
  "type": "alert",
  "data": {
    "severity": "high",
    "category": "soil_health",
    "message": "Salinity level exceeds safe threshold",
    "field_id": "field-1",
    "value": 8.5,
    "threshold": 6.0,
    "timestamp": "2025-01-15T12:00:00Z",
    "recommended_action": "Schedule soil leaching operation"
  }
}
```

---

#### System Metrics Stream

**Server → Client**:
```json
{
  "type": "metrics",
  "data": {
    "cpu_percent": 45.2,
    "memory_mb": 512,
    "requests_per_second": 10.5,
    "active_connections": 15,
    "timestamp": "2025-01-15T12:00:00Z"
  }
}
```

---

#### Heartbeat

**Client → Server** (every 30 seconds):
```json
{
  "type": "ping",
  "data": {
    "timestamp": "2025-01-15T12:00:00Z"
  }
}
```

**Server → Client**:
```json
{
  "type": "pong",
  "data": {
    "timestamp": "2025-01-15T12:00:01Z"
  }
}
```

---

### Complete WebSocket Example

```javascript
const WebSocket = require('ws');

const ws = new WebSocket('ws://localhost:8080/ws');

ws.on('open', () => {
  console.log('Connected to SRA Engine');
  
  // Authenticate
  ws.send(JSON.stringify({
    type: 'auth',
    data: { api_key: process.env.SRA_API_KEY }
  }));
  
  // Subscribe to topics
  ws.send(JSON.stringify({
    type: 'subscribe',
    data: { topics: ['predictions', 'alerts'] }
  }));
  
  // Send soil reading
  ws.send(JSON.stringify({
    type: 'soil_reading',
    data: {
      moisture: 45.5,
      nitrogen: 120.0,
      phosphorus: 80.0,
      potassium: 150.0,
      salinity: 2.5,
      temperature: 25.0
    }
  }));
  
  // Start heartbeat
  setInterval(() => {
    ws.send(JSON.stringify({
      type: 'ping',
      data: { timestamp: new Date().toISOString() }
    }));
  }, 30000);
});

ws.on('message', (data) => {
  const message = JSON.parse(data);
  
  switch (message.type) {
    case 'prediction':
      console.log('Prediction:', message.data);
      break;
    case 'alert':
      console.log('Alert:', message.data);
      break;
    case 'pong':
      console.log('Heartbeat received');
      break;
    default:
      console.log('Unknown message type:', message.type);
  }
});

ws.on('error', (error) => {
  console.error('WebSocket error:', error);
});

ws.on('close', () => {
  console.log('Disconnected from SRA Engine');
});
```

---

## GraphQL API

### Endpoint

```
POST http://localhost:8080/graphql
```

### Playground

Interactive GraphQL playground available at:
```
http://localhost:8080/graphql/playground
```

---

### Schema Overview

```graphql
type Query {
  health: HealthStatus!
  metrics: Metrics!
  configuration: Configuration!
  predict(input: PredictionInput!): Prediction!
  batchPredict(inputs: [PredictionInput!]!): BatchPredictionResult!
}

type Mutation {
  updateConfiguration(input: ConfigurationInput!): Configuration!
  trainModel(data: TrainingDataInput!): TrainingResult!
}

type Subscription {
  predictions: Prediction!
  alerts: Alert!
  metrics: Metrics!
}
```

---

### Queries

#### Health Check

```graphql
query {
  health {
    status
    version
    uptimeSeconds
    timestamp
  }
}
```

**Response**:
```json
{
  "data": {
    "health": {
      "status": "healthy",
      "version": "0.2.0",
      "uptimeSeconds": 3600,
      "timestamp": "2025-01-15T12:00:00Z"
    }
  }
}
```

---

#### Get Metrics

```graphql
query {
  metrics {
    system {
      cpuUsagePercent
      memoryUsedMb
      memoryTotalMb
      uptimeSeconds
    }
    api {
      totalRequests
      requestsPerSecond
      averageLatencyMs
      errorRate
    }
    engine {
      predictionsMade
      averageRmse
      averageMae
    }
  }
}
```

---

#### Single Prediction

```graphql
query {
  predict(input: {
    moisture: 45.5
    nitrogen: 120.0
    phosphorus: 80.0
    potassium: 150.0
    salinity: 2.5
    temperature: 25.0
    soilType: "Loamy"
  }) {
    waterNeeded
    confidence
    adjustedMoisture
    timestamp
    recommendation {
      action
      durationMinutes
      priority
    }
  }
}
```

---

#### Batch Predictions

```graphql
query {
  batchPredict(inputs: [
    {
      moisture: 45.5
      nitrogen: 120.0
      phosphorus: 80.0
      potassium: 150.0
      salinity: 2.5
      temperature: 25.0
      soilType: "Loamy"
    },
    {
      moisture: 50.0
      nitrogen: 110.0
      phosphorus: 75.0
      potassium: 140.0
      salinity: 2.0
      temperature: 24.0
      soilType: "Sandy"
    }
  ]) {
    results {
      waterNeeded
      confidence
      adjustedMoisture
    }
    batchId
    processedCount
    failedCount
    errors {
      index
      message
    }
  }
}
```

---

#### Get Configuration

```graphql
query {
  configuration {
    engine {
      initCs
      csMin
      csMax
      alphaCs
      betaError
      csMode
    }
    noise {
      sinFreq
      sinAmp
      gaussSigma
    }
    simulation {
      steps
      salinityPenalty
      baseTargetMoisture
    }
  }
}
```

---

### Mutations

#### Update Configuration

```graphql
mutation {
  updateConfiguration(input: {
    engine: {
      initCs: 0.45
      alphaCs: 0.06
    }
  }) {
    engine {
      initCs
      alphaCs
    }
  }
}
```

---

#### Train Model

```graphql
mutation {
  trainModel(data: {
    trainingData: [
      {
        moisture: 45.0
        nitrogen: 120.0
        phosphorus: 80.0
        potassium: 150.0
        salinity: 2.5
        targetMoisture: 55.0
        actualWaterApplied: 15.0
      }
    ]
    config: {
      epochs: 100
      learningRate: 0.001
      validationSplit: 0.2
    }
  }) {
    trainingId
    status
    metrics {
      finalLoss
      validationRmse
      validationMae
      epochsCompleted
      trainingTimeSeconds
    }
  }
}
```

---

### Subscriptions

#### Subscribe to Predictions

```graphql
subscription {
  predictions {
    waterNeeded
    confidence
    adjustedMoisture
    timestamp
  }
}
```

---

#### Subscribe to Alerts

```graphql
subscription {
  alerts {
    severity
    category
    message
    fieldId
    timestamp
    recommendedAction
  }
}
```

---

#### Subscribe to Metrics

```graphql
subscription {
  metrics {
    system {
      cpuUsagePercent
      memoryUsedMb
    }
    api {
      requestsPerSecond
    }
  }
}
```

---

## Error Handling

### Error Response Format

```json
{
  "error": {
    "code": "INVALID_INPUT",
    "message": "Moisture value must be between 0 and 100",
    "field": "moisture",
    "value": 150.0,
    "timestamp": "2025-01-15T12:00:00Z"
  }
}
```

### Error Codes

| Code | HTTP Status | Description |
|------|-------------|-------------|
| `INVALID_INPUT` | 400 | Invalid request parameters |
| `UNAUTHORIZED` | 401 | Missing or invalid API key |
| `FORBIDDEN` | 403 | Insufficient permissions |
| `NOT_FOUND` | 404 | Resource not found |
| `RATE_LIMIT_EXCEEDED` | 429 | Too many requests |
| `INTERNAL_ERROR` | 500 | Server error |
| `SERVICE_UNAVAILABLE` | 503 | Service temporarily unavailable |

---

## Rate Limiting

### Default Limits

- **Per IP**: 100 requests per minute
- **Per API Key**: 1000 requests per minute
- **WebSocket Connections**: 10 per IP
- **Burst Allowance**: 20 requests

### Rate Limit Headers

```http
X-RateLimit-Limit: 100
X-RateLimit-Remaining: 85
X-RateLimit-Reset: 1642248000
Retry-After: 60
```

### Rate Limit Exceeded Response

```json
{
  "error": {
    "code": "RATE_LIMIT_EXCEEDED",
    "message": "Rate limit exceeded. Try again in 45 seconds.",
    "limit": 100,
    "window_seconds": 60,
    "retry_after_seconds": 45
  }
}
```

---

## Examples

### Python Client

```python
import requests
import json

API_BASE = "http://localhost:8080/api/v1"
API_KEY = "your-api-key"

headers = {
    "Authorization": f"Bearer {API_KEY}",
    "Content-Type": "application/json"
}

# Single prediction
def predict(soil_reading):
    response = requests.post(
        f"{API_BASE}/predict",
        headers=headers,
        json=soil_reading
    )
    return response.json()

# Example usage
reading = {
    "moisture": 45.5,
    "nitrogen": 120.0,
    "phosphorus": 80.0,
    "potassium": 150.0,
    "salinity": 2.5,
    "temperature": 25.0,
    "soil_type": "Loamy"
}

result = predict(reading)
print(f"Water needed: {result['water_needed']} mm")
print(f"Confidence: {result['confidence']}")
```

---

### Node.js Client

```javascript
const axios = require('axios');

const API_BASE = 'http://localhost:8080/api/v1';
const API_KEY = process.env.SRA_API_KEY;

const client = axios.create({
  baseURL: API_BASE,
  headers: {
    'Authorization': `Bearer ${API_KEY}`,
    'Content-Type': 'application/json'
  }
});

// Single prediction
async function predict(soilReading) {
  try {
    const response = await client.post('/predict', soilReading);
    return response.data;
  } catch (error) {
    console.error('Prediction failed:', error.response?.data || error.message);
    throw error;
  }
}

// Example usage
const reading = {
  moisture: 45.5,
  nitrogen: 120.0,
  phosphorus: 80.0,
  potassium: 150.0,
  salinity: 2.5,
  temperature: 25.0,
  soil_type: 'Loamy'
};

predict(reading)
  .then(result => {
    console.log(`Water needed: ${result.water_needed} mm`);
    console.log(`Confidence: ${result.confidence}`);
  })
  .catch(error => {
    console.error('Error:', error);
  });
```

---

### cURL Examples

```bash
# Health check
curl -H "Authorization: Bearer $SRA_API_KEY" \
     http://localhost:8080/api/v1/health

# Single prediction
curl -X POST \
     -H "Authorization: Bearer $SRA_API_KEY" \
     -H "Content-Type: application/json" \
     -d '{
       "moisture": 45.5,
       "nitrogen": 120.0,
       "phosphorus": 80.0,
       "potassium": 150.0,
       "salinity": 2.5,
       "temperature": 25.0,
       "soil_type": "Loamy"
     }' \
     http://localhost:8080/api/v1/predict

# Batch prediction
curl -X POST \
     -H "Authorization: Bearer $SRA_API_KEY" \
     -H "Content-Type: application/json" \
     -d '{
       "readings": [
         {
           "moisture": 45.5,
           "nitrogen": 120.0,
           "phosphorus": 80.0,
           "potassium": 150.0,
           "salinity": 2.5,
           "temperature": 25.0,
           "soil_type": "Loamy"
         }
       ]
     }' \
     http://localhost:8080/api/v1/predict/batch

# Get metrics
curl -H "Authorization: Bearer $SRA_API_KEY" \
     http://localhost:8080/api/v1/metrics
```

---

## Support

- **API Issues**: https://github.com/yourusername/sra-engine/issues
- **Documentation**: https://github.com/yourusername/sra-engine/docs
- **Examples**: https://github.com/yourusername/sra-engine/examples

---

**Last Updated**: January 2025  
**API Version**: v1  
**Engine Version**: 0.2.0