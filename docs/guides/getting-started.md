# Quick Start Guide: Real-Time Updates & GraphQL

This guide will get you up and running with WebSocket and GraphQL features in SRA Engine.

## Table of Contents

- [Installation](#installation)
- [Starting the Unified Server](#starting-the-unified-server)
- [WebSocket Quick Start](#websocket-quick-start)
- [GraphQL Quick Start](#graphql-quick-start)
- [Complete Example Application](#complete-example-application)

---

## Installation

### Prerequisites

- Rust 1.70 or later
- Cargo

### Add Dependencies

Update your `Cargo.toml`:

```toml
[dependencies]
sra_engine = { version = "0.2.0", features = ["full"] }
tokio = { version = "1.35", features = ["full"] }
```

Or clone the repository:

```bash
git clone https://github.com/yourusername/sra-engine
cd sra-engine
```

### Build with Features

```bash
# Build with all features
cargo build --features full

# Or build with specific features
cargo build --features "server,websocket,graphql"
```

---

## Starting the Unified Server

### Option 1: Using the CLI

```bash
# Start with default settings (all APIs enabled)
cargo run --features full -- server --port 8080

# Or specify which APIs to enable
cargo run --features "server,websocket,graphql"
```

### Option 2: Programmatically

Create a new file `examples/unified_server_demo.rs`:

```rust
use sra_engine::unified_server::{start_unified_server, UnifiedServerConfig};
use sra_engine::controller::EngineConfig;
use sra_engine::sra_engine::{CsMethod, NoiseConfig, SimulationConfig};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    // Configure the engine
    let engine_cfg = EngineConfig {
        target_moisture: 60.0,
        cs_method: CsMethod::Adaptive,
        adaptive: true,
        learning_rate: 0.05,
        moisture_weight: 0.5,
        npk_weight: 0.3,
        salinity_weight: 0.2,
    };

    let noise_cfg = NoiseConfig {
        base_noise: 0.1,
        adaptive_noise: true,
        noise_decay: 0.95,
        min_noise: 0.01,
        max_noise: 0.5,
    };

    let sim_cfg = SimulationConfig {
        time_horizon: 100,
        dt: 1.0,
    };

    // Configure the unified server
    let config = UnifiedServerConfig {
        port: 8080,
        engine_cfg,
        noise_cfg,
        sim_cfg,
        api_keys: vec![], // No authentication for demo
        max_requests_per_minute: Some(100),
        max_requests_per_hour: Some(5000),
        enable_rest: true,
        enable_websocket: true,
        enable_graphql: true,
    };

    println!("🚀 Starting SRA Engine Unified Server...");
    println!("📡 REST API:    http://localhost:8080/api/v1/rest");
    println!("🔌 WebSocket:   ws://localhost:8080/api/v1/ws");
    println!("📊 GraphQL:     http://localhost:8080/api/v1/graphql");
    println!("\n✅ Server is ready!\n");

    // Start the server
    start_unified_server(config).await?;

    Ok(())
}
```

Run it:

```bash
cargo run --example unified_server_demo --features full
```

---

## WebSocket Quick Start

### JavaScript/Node.js Client

Install dependencies:

```bash
npm install ws
```

Create `websocket-client.js`:

```javascript
const WebSocket = require('ws');

// Connect to WebSocket server
const ws = new WebSocket('ws://localhost:8080/api/v1/ws');

ws.on('open', () => {
    console.log('✅ Connected to SRA Engine WebSocket');

    // Subscribe to topics
    ws.send(JSON.stringify({
        type: 'Subscribe',
        data: {
            topics: ['predictions', 'metrics', 'alerts']
        }
    }));

    // Request a prediction
    setTimeout(() => {
        console.log('\n📤 Requesting prediction...');
        ws.send(JSON.stringify({
            type: 'PredictRequest',
            data: {
                salinity: 1.5,
                n: 2.0,
                p: 1.5,
                k: 3.0,
                soil_type: 'loamy',
                temperature: 25.0,
                humidity: 60.0,
                moisture: 40.0,
                device_id: 'sensor-001',
                field_id: 'field-a'
            }
        }));
    }, 1000);
});

ws.on('message', (data) => {
    const message = JSON.parse(data);
    console.log(`\n📨 Received: ${message.type}`);

    switch (message.type) {
        case 'Connected':
            console.log(`   Client ID: ${message.data.client_id}`);
            console.log(`   Server Version: ${message.data.server_version}`);
            break;

        case 'PredictResponse':
            console.log(`   💧 Water Needed: ${message.data.water_needed.toFixed(2)} mm`);
            console.log(`   📊 CS Factor: ${message.data.cs.toFixed(3)}`);
            console.log(`   ✅ Confidence: ${(message.data.confidence * 100).toFixed(1)}%`);
            console.log(`   💡 ${message.data.recommendation}`);
            break;

        case 'MetricsUpdate':
            console.log(`   📊 System Health: ${message.data.metrics.system_health?.toFixed(1)}%`);
            console.log(`   ⏱️  Uptime: ${message.data.uptime_seconds}s`);
            break;

        case 'Alert':
            console.log(`   🚨 [${message.data.severity.toUpperCase()}] ${message.data.message}`);
            break;
    }
});

ws.on('error', (error) => {
    console.error('❌ WebSocket error:', error);
});

ws.on('close', () => {
    console.log('👋 Disconnected from SRA Engine');
});
```

Run it:

```bash
node websocket-client.js
```

### Python WebSocket Client

Install dependencies:

```bash
pip install websockets asyncio
```

Create `websocket_client.py`:

```python
import asyncio
import websockets
import json

async def connect_to_sra():
    uri = "ws://localhost:8080/api/v1/ws"
    
    async with websockets.connect(uri) as websocket:
        print("✅ Connected to SRA Engine WebSocket")
        
        # Subscribe to topics
        await websocket.send(json.dumps({
            "type": "Subscribe",
            "data": {
                "topics": ["predictions", "alerts"]
            }
        }))
        
        # Request a prediction
        await asyncio.sleep(1)
        print("\n📤 Requesting prediction...")
        await websocket.send(json.dumps({
            "type": "PredictRequest",
            "data": {
                "salinity": 1.5,
                "n": 2.0,
                "p": 1.5,
                "k": 3.0,
                "soil_type": "loamy",
                "temperature": 25.0,
                "humidity": 60.0,
                "moisture": 40.0,
                "device_id": "sensor-001"
            }
        }))
        
        # Listen for messages
        while True:
            try:
                message_str = await asyncio.wait_for(websocket.recv(), timeout=30.0)
                message = json.loads(message_str)
                
                print(f"\n📨 Received: {message['type']}")
                
                if message['type'] == 'Connected':
                    print(f"   Client ID: {message['data']['client_id']}")
                
                elif message['type'] == 'PredictResponse':
                    data = message['data']
                    print(f"   💧 Water Needed: {data['water_needed']:.2f} mm")
                    print(f"   📊 CS Factor: {data['cs']:.3f}")
                    print(f"   ✅ Confidence: {data['confidence'] * 100:.1f}%")
                    print(f"   💡 {data['recommendation']}")
                
                elif message['type'] == 'Alert':
                    data = message['data']
                    print(f"   🚨 [{data['severity'].upper()}] {data['message']}")
                    
            except asyncio.TimeoutError:
                # Send ping to keep connection alive
                await websocket.send(json.dumps({
                    "type": "Ping",
                    "data": {"timestamp": "2024-01-01T00:00:00Z"}
                }))

if __name__ == "__main__":
    asyncio.run(connect_to_sra())
```

Run it:

```bash
python websocket_client.py
```

### Browser WebSocket Client

Create `websocket-client.html`:

```html
<!DOCTYPE html>
<html>
<head>
    <title>SRA Engine WebSocket Client</title>
    <style>
        body {
            font-family: Arial, sans-serif;
            max-width: 800px;
            margin: 50px auto;
            padding: 20px;
        }
        .log {
            background: #f4f4f4;
            padding: 15px;
            border-radius: 5px;
            height: 400px;
            overflow-y: auto;
            margin: 20px 0;
        }
        .log-entry {
            margin: 5px 0;
            padding: 5px;
            border-left: 3px solid #007bff;
            padding-left: 10px;
        }
        button {
            background: #007bff;
            color: white;
            border: none;
            padding: 10px 20px;
            border-radius: 5px;
            cursor: pointer;
            margin: 5px;
        }
        button:hover {
            background: #0056b3;
        }
        input, select {
            margin: 5px;
            padding: 8px;
            border-radius: 3px;
            border: 1px solid #ccc;
        }
    </style>
</head>
<body>
    <h1>🌱 SRA Engine WebSocket Client</h1>
    
    <div>
        <button id="connect">Connect</button>
        <button id="disconnect">Disconnect</button>
        <button id="subscribe">Subscribe to All</button>
        <button id="predict">Request Prediction</button>
    </div>

    <h3>Prediction Parameters</h3>
    <div>
        <input id="salinity" type="number" placeholder="Salinity" value="1.5" step="0.1">
        <input id="n" type="number" placeholder="N" value="2.0" step="0.1">
        <input id="p" type="number" placeholder="P" value="1.5" step="0.1">
        <input id="k" type="number" placeholder="K" value="3.0" step="0.1">
        <select id="soilType">
            <option value="sandy">Sandy</option>
            <option value="loamy" selected>Loamy</option>
            <option value="clay">Clay</option>
            <option value="silt">Silt</option>
        </select>
        <input id="temperature" type="number" placeholder="Temperature" value="25.0" step="0.1">
    </div>

    <h3>Message Log</h3>
    <div id="log" class="log"></div>

    <script>
        let ws = null;

        function log(message, type = 'info') {
            const logDiv = document.getElementById('log');
            const entry = document.createElement('div');
            entry.className = 'log-entry';
            entry.textContent = `[${new Date().toLocaleTimeString()}] ${message}`;
            logDiv.appendChild(entry);
            logDiv.scrollTop = logDiv.scrollHeight;
        }

        document.getElementById('connect').onclick = () => {
            ws = new WebSocket('ws://localhost:8080/api/v1/ws');

            ws.onopen = () => {
                log('✅ Connected to SRA Engine');
            };

            ws.onmessage = (event) => {
                const message = JSON.parse(event.data);
                
                switch (message.type) {
                    case 'Connected':
                        log(`🎉 Client ID: ${message.data.client_id}`);
                        break;
                    
                    case 'PredictResponse':
                        log(`💧 Water Needed: ${message.data.water_needed.toFixed(2)} mm`);
                        log(`📊 CS: ${message.data.cs.toFixed(3)}, Confidence: ${(message.data.confidence * 100).toFixed(1)}%`);
                        log(`💡 ${message.data.recommendation}`);
                        break;
                    
                    case 'MetricsUpdate':
                        log(`📊 Metrics Update - Uptime: ${message.data.uptime_seconds}s`);
                        break;
                    
                    case 'Alert':
                        log(`🚨 [${message.data.severity}] ${message.data.message}`);
                        break;
                    
                    default:
                        log(`📨 ${message.type}: ${JSON.stringify(message.data)}`);
                }
            };

            ws.onerror = (error) => {
                log('❌ WebSocket error');
            };

            ws.onclose = () => {
                log('👋 Disconnected');
            };
        };

        document.getElementById('disconnect').onclick = () => {
            if (ws) {
                ws.close();
                ws = null;
            }
        };

        document.getElementById('subscribe').onclick = () => {
            if (ws && ws.readyState === WebSocket.OPEN) {
                ws.send(JSON.stringify({
                    type: 'Subscribe',
                    data: {
                        topics: ['predictions', 'metrics', 'alerts', 'sensors', 'state']
                    }
                }));
                log('📡 Subscribed to all topics');
            }
        };

        document.getElementById('predict').onclick = () => {
            if (ws && ws.readyState === WebSocket.OPEN) {
                const data = {
                    type: 'PredictRequest',
                    data: {
                        salinity: parseFloat(document.getElementById('salinity').value),
                        n: parseFloat(document.getElementById('n').value),
                        p: parseFloat(document.getElementById('p').value),
                        k: parseFloat(document.getElementById('k').value),
                        soil_type: document.getElementById('soilType').value,
                        temperature: parseFloat(document.getElementById('temperature').value),
                        humidity: 60.0,
                        moisture: 40.0,
                        device_id: 'browser-client'
                    }
                };
                ws.send(JSON.stringify(data));
                log('📤 Prediction request sent');
            }
        };
    </script>
</body>
</html>
```

Open in browser: `file:///path/to/websocket-client.html`

---

## GraphQL Quick Start

### Using GraphQL Playground

1. Start the server
2. Open your browser to: `http://localhost:8080/api/v1/graphql`
3. Try these queries:

**Health Check:**
```graphql
query Health {
  health {
    status
    version
    uptimeSeconds
    totalPredictions
    successRate
  }
}
```

**Request Prediction:**
```graphql
mutation Predict {
  predict(input: {
    salinity: 1.5
    n: 2.0
    p: 1.5
    k: 3.0
    soilType: "loamy"
    temperature: 25.0
    humidity: 60.0
    moisture: 40.0
    deviceId: "sensor-001"
  }) {
    waterNeeded
    cs
    confidence
    recommendation
    timestamp
  }
}
```

### cURL Examples

**Health Check:**
```bash
curl -X POST http://localhost:8080/api/v1/graphql \
  -H "Content-Type: application/json" \
  -d '{"query": "{ health { status version } }"}'
```

**Prediction:**
```bash
curl -X POST http://localhost:8080/api/v1/graphql \
  -H "Content-Type: application/json" \
  -d '{
    "query": "mutation Predict($input: PredictionInput!) { predict(input: $input) { waterNeeded cs confidence recommendation } }",
    "variables": {
      "input": {
        "salinity": 1.5,
        "n": 2.0,
        "p": 1.5,
        "k": 3.0,
        "soilType": "loamy",
        "temperature": 25.0
      }
    }
  }'
```

### Python GraphQL Client

Install dependencies:

```bash
pip install requests
```

Create `graphql_client.py`:

```python
import requests
import json

GRAPHQL_URL = "http://localhost:8080/api/v1/graphql"

def execute_query(query, variables=None):
    payload = {"query": query}
    if variables:
        payload["variables"] = variables
    
    response = requests.post(GRAPHQL_URL, json=payload)
    return response.json()

# Health check
health_query = """
    query Health {
        health {
            status
            version
            totalPredictions
            successRate
        }
    }
"""

print("🏥 Health Check:")
result = execute_query(health_query)
print(json.dumps(result, indent=2))

# Prediction
predict_mutation = """
    mutation Predict($input: PredictionInput!) {
        predict(input: $input) {
            waterNeeded
            cs
            confidence
            recommendation
            timestamp
        }
    }
"""

variables = {
    "input": {
        "salinity": 1.5,
        "n": 2.0,
        "p": 1.5,
        "k": 3.0,
        "soilType": "loamy",
        "temperature": 25.0,
        "humidity": 60.0,
        "moisture": 40.0,
        "deviceId": "sensor-001"
    }
}

print("\n💧 Prediction Request:")
result = execute_query(predict_mutation, variables)
print(json.dumps(result, indent=2))

# Batch predictions
batch_mutation = """
    mutation BatchPredict($inputs: [PredictionInput!]!) {
        batchPredict(inputs: $inputs) {
            predictions {
                waterNeeded
                cs
                deviceId
            }
            total
            successful
            failed
            processingTimeMs
        }
    }
"""

batch_variables = {
    "inputs": [
        {
            "salinity": 1.5,
            "n": 2.0,
            "p": 1.5,
            "k": 3.0,
            "soilType": "sandy",
            "temperature": 25.0,
            "deviceId": "sensor-001"
        },
        {
            "salinity": 2.0,
            "n": 2.5,
            "p": 2.0,
            "k": 3.5,
            "soilType": "clay",
            "temperature": 28.0,
            "deviceId": "sensor-002"
        }
    ]
}

print("\n📦 Batch Predictions:")
result = execute_query(batch_mutation, batch_variables)
print(json.dumps(result, indent=2))
```

Run it:

```bash
python graphql_client.py
```

---

## Complete Example Application

### IoT Dashboard with Real-Time Updates

Create `dashboard.html`:

```html
<!DOCTYPE html>
<html>
<head>
    <title>SRA Engine Dashboard</title>
    <style>
        * { margin: 0; padding: 0; box-sizing: border-box; }
        body {
            font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
            background: #0f1419;
            color: #fff;
        }
        .container {
            max-width: 1400px;
            margin: 0 auto;
            padding: 20px;
        }
        h1 { margin-bottom: 20px; }
        .status {
            display: inline-block;
            width: 10px;
            height: 10px;
            border-radius: 50%;
            margin-right: 10px;
        }
        .status.connected { background: #00ff00; }
        .status.disconnected { background: #ff0000; }
        .grid {
            display: grid;
            grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
            gap: 20px;
            margin-top: 20px;
        }
        .card {
            background: #1a1f2e;
            border-radius: 8px;
            padding: 20px;
            border: 1px solid #2a3f5f;
        }
        .card h3 {
            margin-bottom: 15px;
            color: #58a6ff;
        }
        .metric {
            display: flex;
            justify-content: space-between;
            margin: 10px 0;
            padding: 8px;
            background: #0d1117;
            border-radius: 4px;
        }
        .metric-value {
            font-weight: bold;
            color: #58a6ff;
        }
        button {
            background: #238636;
            color: white;
            border: none;
            padding: 10px 20px;
            border-radius: 5px;
            cursor: pointer;
            margin: 5px;
        }
        button:hover { background: #2ea043; }
        button:disabled { background: #666; cursor: not-allowed; }
        .alert {
            padding: 10px;
            margin: 10px 0;
            border-radius: 4px;
            border-left: 4px solid;
        }
        .alert.info { border-color: #58a6ff; background: #1a2332; }
        .alert.warning { border-color: #f0ad4e; background: #332a1a; }
        .alert.error { border-color: #f85149; background: #331a1a; }
    </style>
</head>
<body>
    <div class="container">
        <h1>
            <span id="statusIndicator" class="status disconnected"></span>
            SRA Engine Real-Time Dashboard
        </h1>

        <div>
            <button id="connectBtn" onclick="connect()">Connect</button>
            <button id="disconnectBtn" onclick="disconnect()" disabled>Disconnect</button>
            <button id="predictBtn" onclick="requestPrediction()" disabled>Request Prediction</button>
        </div>

        <div class="grid">
            <div class="card">
                <h3>📊 System Health</h3>
                <div class="metric">
                    <span>Status</span>
                    <span id="health-status" class="metric-value">-</span>
                </div>
                <div class="metric">
                    <span>Uptime</span>
                    <span id="uptime" class="metric-value">-</span>
                </div>
                <div class="metric">
                    <span>Total Predictions</span>
                    <span id="total-predictions" class="metric-value">-</span>
                </div>
                <div class="metric">
                    <span>Success Rate</span>
                    <span id="success-rate" class="metric-value">-</span>
                </div>
            </div>

            <div class="card">
                <h3>💧 Latest Prediction</h3>
                <div class="metric">
                    <span>Water Needed</span>
                    <span id="water-needed" class="metric-value">-</span>
                </div>
                <div class="metric">
                    <span>CS Factor</span>
                    <span id="cs-factor" class="metric-value">-</span>
                </div>
                <div class="metric">
                    <span>Confidence</span>
                    <span id="confidence" class="metric-value">-</span>
                </div>
                <div class="metric">
                    <span>Device</span>
                    <span id="device-id" class="metric-value">-</span>
                </div>
            </div>

            <div class="card">
                <h3>🚨 Alerts</h3>
                <div id="alerts"></div>
            </div>

            <div class="card">
                <h3>📈 System Metrics</h3>
                <div class="metric">
                    <span>Avg CS</span>
                    <span id="avg-cs" class="metric-value">-</span>
                </div>
                <div class="metric">
                    <span>CS Stability</span>
                    <span id="cs-stability" class="metric-value">-</span>
                </div>
                <div class="metric">
                    <span>System Health</span>
                    <span id="system-health" class="metric-value">-</span>
                </div>
            </div>
        </div>
    </div>

    <script>
        let ws = null;

        function connect() {
            ws = new WebSocket('ws://localhost:8080/api/v1/ws');

            ws.onopen = () => {
                console.log('Connected');
                document.getElementById('statusIndicator').className = 'status connected';
                document.getElementById('connectBtn').disabled = true;
                document.getElementById('disconnectBtn').disabled = false;
                document.getElementById('predictBtn').disabled = false;

                // Subscribe to all topics
                ws.send(JSON.stringify({
                    type: 'Subscribe',
                    data: { topics: ['predictions', 'metrics', 'alerts', 'state'] }
                }));

                // Fetch initial health via GraphQL
                fetchHealth();
            };

            ws.onmessage = (event) => {
                const message = JSON.parse(event.data);
                handleMessage(message);
            };

            ws.onclose = () => {
                console.log('Disconnected');
                document.getElementById('statusIndicator').className = 'status disconnected';
                document.getElementById('connectBtn').disabled = false;
                document.getElementById('disconnectBtn').disabled = true;
                document.getElementById('predictBtn').disabled = true;
            };
        }

        function disconnect() {
            if (ws) ws.close();
        }

        function requestPrediction() {
            if (ws && ws.readyState === WebSocket.OPEN) {
                ws.send(JSON.stringify({
                    type: 'PredictRequest',
                    data: {
                        salinity: 1.5 + Math.random(),
                        n: 2.0,
                        p: 1.5,
                        k: 3.0,
                        soil_type: 'loamy',
                        temperature: 25.0 + Math.random() * 5,
                        humidity: 60.0,
                        moisture: 40.0 - Math.random() * 10,
                        device_id: 'dashboard-' + Date.now()
                    }
                }));
            }
        }

        function handleMessage(message) {
            switch (message.type) {
                case 'PredictResponse':
                    const pred = message.data;
                    document.getElementById('water-needed').textContent = pred.water_needed.toFixed(2) + ' mm';
                    document.getElementById('cs-factor').textContent = pred.cs.toFixed(3);
                    document.getElementById('confidence').textContent = (pred.confidence * 100).toFixed(1) + '%';
                    document.getElementById('device-id').textContent = pred.device_id || 'N/A';
                    break;

                case 'MetricsUpdate':
                    const metrics = message.data.metrics;
                    document.getElementById('uptime').textContent = formatUptime(message.data.uptime_seconds);
                    if (metrics.avg_cs !== undefined) {
                        document.getElementById('avg-cs').textContent = metrics.avg_cs.toFixed(3);
                    }
                    if (metrics.cs_stability !== undefined) {
                        document.getElementById('cs-stability').textContent = metrics.cs_stability.toFixed(3);
                    }
                    if (metrics.system_health !== undefined) {
                        document.getElementById('system-health').textContent = metrics.system_health.toFixed(1) + '%';
                    }
                    break;

                case 'Alert':
                    addAlert(message.data);
                    break;
            }
        }

        async function fetchHealth() {
            const response = await fetch('http://localhost:8080/api/v1/graphql', {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({
                    query: '{ health { status totalPredictions successRate } }'
                })
            });
            const result = await response.json();
            if (result.data && result.data.health) {
                const health = result.data.health;
                document.getElementById('health-status').textContent = health.status;
                document.getElementById('total-predictions').textContent = health.totalPredictions;
                document.getElementById('success-rate').textContent = health.successRate.toFixed(1) + '%';
            }
        }

        function addAlert(alert) {
            const alertsDiv = document.getElementById('alerts');
            const alertEl = document.createElement('div');
            alertEl.className = `alert ${alert.severity}`;
            alertEl.textContent = `[${alert.severity}] ${alert.message}`;
            alertsDiv.insertBefore(alertEl, alertsDiv.firstChild);
            
            // Keep only last 5 alerts
            while (alertsDiv.children.length > 5) {
                alertsDiv.removeChild(alertsDiv.lastChild);
            }
        }

        function formatUptime(seconds) {
            const hours = Math.floor(seconds / 3600);
            const minutes = Math.floor((seconds % 3600) / 60);
            return `${hours}h ${minutes}m`;
        }

        // Auto-refresh health every 10 seconds
        setInterval(() => {
            if (ws && ws.readyState === WebSocket.OPEN) {
                fetchHealth();
            }
        }, 10000);
    </script>
</body>
</html>
```

Open `dashboard.html` in your browser and click "Connect"!

---

## Next Steps

1. **Explore the API Documentation**: See `docs/API_DOCS.md` for complete API reference
2. **Run the Examples**: Check out the `examples/` directory for more code samples
3. **Build Your Application**: Integrate SRA Engine into your IoT or agricultural system
4