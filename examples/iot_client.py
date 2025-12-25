#!/usr/bin/env python3
"""
SRA Engine IoT Client Example
==============================

This script demonstrates how to integrate IoT devices with the SRA Engine REST API
for intelligent irrigation management.

Features:
- Single and batch predictions
- Error handling and retries
- Rate limiting awareness
- Device identification
- Comprehensive logging

Usage:
    python iot_client.py --api-url http://localhost:8080 --api-key your-key
"""

import argparse
import json
import logging
import sys
import time
from datetime import datetime
from typing import Dict, List, Optional

try:
    import requests
except ImportError:
    print("Error: requests library not found. Install with: pip install requests")
    sys.exit(1)


class SRAIoTClient:
    """Client for interacting with SRA Engine REST API"""

    def __init__(
        self,
        api_url: str,
        api_key: Optional[str] = None,
        device_id: str = "python-client-001",
        timeout: int = 10,
        max_retries: int = 3,
    ):
        """
        Initialize the IoT client.

        Args:
            api_url: Base URL of the SRA Engine API
            api_key: Optional API key for authentication
            device_id: Unique identifier for this device
            timeout: Request timeout in seconds
            max_retries: Maximum number of retry attempts
        """
        self.api_url = api_url.rstrip("/")
        self.api_key = api_key
        self.device_id = device_id
        self.timeout = timeout
        self.max_retries = max_retries
        self.session = requests.Session()

        # Configure logging
        self.logger = logging.getLogger(__name__)

    def _get_headers(self) -> Dict[str, str]:
        """Get request headers with authentication"""
        headers = {
            "Content-Type": "application/json",
            "X-Device-ID": self.device_id,
        }

        if self.api_key:
            headers["X-API-Key"] = self.api_key

        return headers

    def _make_request(
        self, method: str, endpoint: str, data: Optional[Dict] = None
    ) -> Optional[Dict]:
        """
        Make HTTP request with retry logic.

        Args:
            method: HTTP method (GET, POST)
            endpoint: API endpoint
            data: Optional request body

        Returns:
            Response data or None on failure
        """
        url = f"{self.api_url}{endpoint}"
        headers = self._get_headers()

        for attempt in range(self.max_retries):
            try:
                if method.upper() == "GET":
                    response = self.session.get(
                        url, headers=headers, timeout=self.timeout
                    )
                elif method.upper() == "POST":
                    response = self.session.post(
                        url, headers=headers, json=data, timeout=self.timeout
                    )
                else:
                    raise ValueError(f"Unsupported HTTP method: {method}")

                # Check for success
                if response.status_code == 200:
                    return response.json()

                # Handle rate limiting
                elif response.status_code == 429:
                    self.logger.warning("Rate limit exceeded. Waiting before retry...")
                    time.sleep(5 * (attempt + 1))  # Exponential backoff
                    continue

                # Handle other errors
                else:
                    error_data = response.json() if response.text else {}
                    self.logger.error(
                        f"API error (HTTP {response.status_code}): "
                        f"{error_data.get('error', 'Unknown error')}"
                    )

                    if response.status_code < 500:  # Client error, don't retry
                        return None

            except requests.exceptions.Timeout:
                self.logger.warning(
                    f"Request timeout (attempt {attempt + 1}/{self.max_retries})"
                )
            except requests.exceptions.RequestException as e:
                self.logger.error(f"Request failed: {e}")

            # Wait before retry
            if attempt < self.max_retries - 1:
                wait_time = 2**attempt  # Exponential backoff
                self.logger.info(f"Retrying in {wait_time} seconds...")
                time.sleep(wait_time)

        self.logger.error("Max retries exceeded")
        return None

    def health_check(self) -> Optional[Dict]:
        """
        Check API health and status.

        Returns:
            Health status information
        """
        self.logger.info("Checking API health...")
        return self._make_request("GET", "/api/v1/health")

    def predict(
        self,
        salinity: float,
        n: float,
        p: float,
        k: float,
        soil_type: str,
        temperature: float,
        humidity: float,
        moisture: float,
        field_id: Optional[str] = None,
        location: Optional[Dict[str, float]] = None,
    ) -> Optional[Dict]:
        """
        Get water recommendation for sensor readings.

        Args:
            salinity: Soil salinity (dS/m)
            n: Nitrogen content (ppm)
            p: Phosphorus content (ppm)
            k: Potassium content (ppm)
            soil_type: Soil type (sandy, loamy, clay, silty, peaty, chalky)
            temperature: Temperature (°C)
            humidity: Relative humidity (%)
            moisture: Soil moisture (%)
            field_id: Optional field identifier
            location: Optional GPS coordinates {latitude, longitude}

        Returns:
            Prediction result with water recommendation
        """
        data = {
            "salinity": salinity,
            "n": n,
            "p": p,
            "k": k,
            "soil_type": soil_type,
            "temperature": temperature,
            "humidity": humidity,
            "moisture": moisture,
            "device_id": self.device_id,
        }

        if field_id:
            data["field_id"] = field_id

        if location:
            data["location"] = location

        self.logger.info(f"Requesting prediction for device {self.device_id}...")
        return self._make_request("POST", "/api/v1/predict", data)

    def batch_predict(
        self, readings: List[Dict], stop_on_error: bool = False
    ) -> Optional[Dict]:
        """
        Get water recommendations for multiple readings.

        Args:
            readings: List of sensor readings (max 100)
            stop_on_error: Stop processing on first error

        Returns:
            Batch prediction results
        """
        if len(readings) > 100:
            self.logger.error("Batch size exceeds maximum of 100 readings")
            return None

        data = {"readings": readings, "stop_on_error": stop_on_error}

        self.logger.info(f"Requesting batch prediction for {len(readings)} readings...")
        return self._make_request("POST", "/api/v1/batch", data)

    def validate(self, **kwargs) -> bool:
        """
        Validate sensor data without making a prediction.

        Args:
            **kwargs: Same parameters as predict()

        Returns:
            True if valid, False otherwise
        """
        data = {
            "salinity": kwargs.get("salinity"),
            "n": kwargs.get("n"),
            "p": kwargs.get("p"),
            "k": kwargs.get("k"),
            "soil_type": kwargs.get("soil_type"),
            "temperature": kwargs.get("temperature"),
            "humidity": kwargs.get("humidity"),
            "moisture": kwargs.get("moisture"),
            "device_id": self.device_id,
        }

        result = self._make_request("POST", "/api/v1/validate", data)
        return result is not None

    def get_metrics(self) -> Optional[Dict]:
        """
        Get system and API metrics.

        Returns:
            Metrics information
        """
        self.logger.info("Fetching metrics...")
        return self._make_request("GET", "/api/v1/metrics")


def print_prediction(result: Dict):
    """Pretty print prediction result"""
    print("\n" + "=" * 70)
    print("IRRIGATION RECOMMENDATION")
    print("=" * 70)
    print(f"💧 Water Needed:     {result['water_needed']:.2f} L/m²")
    print(f"🎯 Target Moisture:  {result['target_moisture']:.1f}%")
    print(
        f"📊 Confidence:       {result['confidence'].upper()} ({result['confidence_score']:.2f})"
    )
    print(f"⚖️  Cs Coefficient:   {result['cs']:.4f}")
    print(f"📐 N Component:      {result['n_component']:.2f} L/m²")
    print(f"🎲 R Component:      {result['r_component']:.2f} L/m²")
    print(f"📉 Error:            {result['error']:.4f}")
    print(f"📈 Variance:         {result['variance']:.4f}")
    print(f"🕐 Timestamp:        {result['timestamp']}")
    print("\n💡 Recommendation:")
    print(f"   {result['recommendation']}")
    print("=" * 70 + "\n")


def print_health(health: Dict):
    """Pretty print health status"""
    print("\n" + "=" * 70)
    print("API HEALTH STATUS")
    print("=" * 70)
    print(f"Status:              {health['status'].upper()}")
    print(f"Version:             {health['version']}")
    print(f"Uptime:              {health['uptime_seconds']} seconds")
    print(f"Total Predictions:   {health['total_predictions']}")
    print(f"Success Rate:        {health['success_rate']:.2f}%")
    print(f"Avg Response Time:   {health['avg_response_time_ms']:.2f} ms")
    if health.get("last_prediction"):
        print(f"Last Prediction:     {health['last_prediction']}")
    print("=" * 70 + "\n")


def example_single_prediction(client: SRAIoTClient):
    """Example: Single sensor reading prediction"""
    print("\n📡 Example 1: Single Prediction")
    print("-" * 70)

    # Simulate sensor readings
    result = client.predict(
        salinity=2.5,
        n=50.0,
        p=30.0,
        k=40.0,
        soil_type="loamy",
        temperature=25.0,
        humidity=60.0,
        moisture=45.0,
        field_id="field-A",
        location={"latitude": 40.7128, "longitude": -74.0060},
    )

    if result:
        print_prediction(result)
    else:
        print("❌ Prediction failed")


def example_batch_prediction(client: SRAIoTClient):
    """Example: Batch prediction for multiple sensors"""
    print("\n📡 Example 2: Batch Prediction")
    print("-" * 70)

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
            "device_id": "sensor-001",
            "field_id": "field-A",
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
            "device_id": "sensor-002",
            "field_id": "field-B",
        },
        {
            "salinity": 2.2,
            "n": 55.0,
            "p": 28.0,
            "k": 42.0,
            "soil_type": "clay",
            "temperature": 23.0,
            "humidity": 65.0,
            "moisture": 50.0,
            "device_id": "sensor-003",
            "field_id": "field-C",
        },
    ]

    result = client.batch_predict(readings)

    if result:
        print(f"\n✅ Batch Results:")
        print(f"   Total:       {result['total']}")
        print(f"   Successful:  {result['successful']}")
        print(f"   Failed:      {result['failed']}")
        print(f"   Time:        {result['processing_time_ms']} ms")

        if result["results"]:
            print(
                f"\n   Sample result from {result['results'][0].get('field_id', 'unknown')}:"
            )
            print(f"   Water needed: {result['results'][0]['water_needed']:.2f} L/m²")

        if result["errors"]:
            print(f"\n   ⚠️  Errors:")
            for error in result["errors"]:
                print(f"      - Index {error['index']}: {error['error']}")
    else:
        print("❌ Batch prediction failed")


def example_validation(client: SRAIoTClient):
    """Example: Validate sensor data"""
    print("\n📡 Example 3: Data Validation")
    print("-" * 70)

    # Valid data
    is_valid = client.validate(
        salinity=2.5,
        n=50.0,
        p=30.0,
        k=40.0,
        soil_type="loamy",
        temperature=25.0,
        humidity=60.0,
        moisture=45.0,
    )
    print(f"Valid data: {'✅ PASS' if is_valid else '❌ FAIL'}")

    # Invalid data (out of range temperature)
    is_valid = client.validate(
        salinity=2.5,
        n=50.0,
        p=30.0,
        k=40.0,
        soil_type="loamy",
        temperature=100.0,  # Invalid
        humidity=60.0,
        moisture=45.0,
    )
    print(
        f"Invalid data: {'✅ PASS (should fail)' if not is_valid else '❌ FAIL (should have failed)'}"
    )


def example_monitoring(client: SRAIoTClient):
    """Example: Monitor API health and metrics"""
    print("\n📡 Example 4: Health Check & Metrics")
    print("-" * 70)

    # Health check
    health = client.health_check()
    if health:
        print_health(health)

    # Metrics
    metrics = client.get_metrics()
    if metrics:
        print("📊 API Metrics:")
        print(
            f"   Total Requests:           {metrics['api_metrics']['total_requests']}"
        )
        print(
            f"   Total Predictions:        {metrics['api_metrics']['total_predictions']}"
        )
        print(
            f"   Success Rate:             {metrics['api_metrics']['success_rate']:.2f}%"
        )
        print(
            f"   Avg Response Time:        {metrics['api_metrics']['avg_response_time_ms']:.2f} ms"
        )
        print(f"\n🔧 System Metrics:")
        print(f"   Avg Cs:                   {metrics['system_metrics']['avg_cs']:.4f}")
        print(
            f"   System Health:            {metrics['system_metrics']['system_health']:.4f}"
        )
        print(
            f"   Energy Efficiency:        {metrics['system_metrics']['energy_efficiency']:.4f}"
        )


def run_continuous_monitoring(client: SRAIoTClient, interval: int = 300):
    """
    Run continuous monitoring loop (like a real IoT device).

    Args:
        client: SRA IoT client instance
        interval: Check interval in seconds
    """
    print("\n🔄 Starting continuous monitoring mode...")
    print(f"   Interval: {interval} seconds")
    print("   Press Ctrl+C to stop\n")

    try:
        iteration = 0
        while True:
            iteration += 1
            print(
                f"\n[{datetime.now().strftime('%Y-%m-%d %H:%M:%S')}] Iteration #{iteration}"
            )

            # Simulate reading sensors
            # In a real device, you'd read actual sensor values here
            sensor_data = {
                "salinity": 2.5 + (iteration % 10) * 0.1,
                "n": 50.0 + (iteration % 5) * 2.0,
                "p": 30.0,
                "k": 40.0,
                "soil_type": "loamy",
                "temperature": 25.0 + (iteration % 8) * 0.5,
                "humidity": 60.0 - (iteration % 10) * 1.0,
                "moisture": 45.0 - (iteration % 15) * 0.5,
            }

            # Get recommendation
            result = client.predict(**sensor_data)

            if result:
                water_needed = result["water_needed"]
                confidence = result["confidence"]

                print(f"   💧 Water: {water_needed:.2f} L/m²")
                print(f"   📊 Confidence: {confidence}")
                print(f"   💡 {result['recommendation']}")

                # In a real device, you'd activate irrigation here
                if water_needed > 5.0:
                    print(
                        f"   🚰 [SIMULATED] Activating irrigation for {water_needed:.2f} L/m²"
                    )
            else:
                print("   ❌ Failed to get recommendation")

            # Wait for next check
            time.sleep(interval)

    except KeyboardInterrupt:
        print("\n\n⏹️  Monitoring stopped by user")


def main():
    """Main entry point"""
    parser = argparse.ArgumentParser(
        description="SRA Engine IoT Client - Smart Irrigation API Example"
    )
    parser.add_argument(
        "--api-url",
        default="http://localhost:8080",
        help="API base URL (default: http://localhost:8080)",
    )
    parser.add_argument("--api-key", help="API key for authentication")
    parser.add_argument(
        "--device-id",
        default="python-client-001",
        help="Device identifier (default: python-client-001)",
    )
    parser.add_argument(
        "--timeout",
        type=int,
        default=10,
        help="Request timeout in seconds (default: 10)",
    )
    parser.add_argument(
        "--continuous",
        action="store_true",
        help="Run in continuous monitoring mode",
    )
    parser.add_argument(
        "--interval",
        type=int,
        default=300,
        help="Check interval for continuous mode in seconds (default: 300)",
    )
    parser.add_argument("--verbose", action="store_true", help="Enable verbose logging")

    args = parser.parse_args()

    # Configure logging
    log_level = logging.DEBUG if args.verbose else logging.INFO
    logging.basicConfig(
        level=log_level,
        format="%(asctime)s - %(name)s - %(levelname)s - %(message)s",
    )

    # Create client
    print("\n" + "=" * 70)
    print("SRA ENGINE IoT CLIENT")
    print("=" * 70)
    print(f"API URL:     {args.api_url}")
    print(f"Device ID:   {args.device_id}")
    print(f"Auth:        {'Enabled' if args.api_key else 'Disabled'}")
    print("=" * 70)

    client = SRAIoTClient(
        api_url=args.api_url,
        api_key=args.api_key,
        device_id=args.device_id,
        timeout=args.timeout,
    )

    # Run examples or continuous mode
    if args.continuous:
        run_continuous_monitoring(client, args.interval)
    else:
        # Run all examples
        example_monitoring(client)
        example_single_prediction(client)
        example_batch_prediction(client)
        example_validation(client)

        print("\n✅ All examples completed!")
        print("\n💡 TIP: Run with --continuous flag for real-time monitoring mode")
        print("   Example: python iot_client.py --continuous --interval 60\n")


if __name__ == "__main__":
    main()
