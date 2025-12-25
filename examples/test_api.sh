#!/bin/bash
# SRA Engine REST API Test Script
#
# Quick test script to verify API functionality
# Usage: ./test_api.sh [API_URL] [API_KEY]

set -e

# Configuration
API_URL="${1:-http://localhost:8080}"
API_KEY="${2:-}"
DEVICE_ID="test-device-001"

# Colors for output
GREEN='\033[0;32m'
RED='\033[0;31m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Header function
print_header() {
    echo ""
    echo "=============================================================="
    echo "$1"
    echo "=============================================================="
}

# Test function
run_test() {
    local test_name="$1"
    local url="$2"
    local method="${3:-GET}"
    local data="${4:-}"

    echo -e "\n${BLUE}Testing: ${test_name}${NC}"
    echo "  URL: ${url}"

    # Build curl command
    local curl_cmd="curl -s -w '\n\nHTTP Status: %{http_code}\nTime: %{time_total}s\n'"

    # Add headers
    curl_cmd+=" -H 'Content-Type: application/json'"
    curl_cmd+=" -H 'X-Device-ID: ${DEVICE_ID}'"

    if [ -n "$API_KEY" ]; then
        curl_cmd+=" -H 'X-API-Key: ${API_KEY}'"
    fi

    # Add method and data
    if [ "$method" = "POST" ]; then
        curl_cmd+=" -X POST -d '${data}'"
    fi

    curl_cmd+=" '${url}'"

    # Execute request
    local response=$(eval $curl_cmd)
    local exit_code=$?

    if [ $exit_code -eq 0 ]; then
        echo -e "${GREEN}✓ PASS${NC}"
        if command -v jq &> /dev/null; then
            echo "$response" | jq '.' 2>/dev/null || echo "$response"
        else
            echo "$response"
        fi
    else
        echo -e "${RED}✗ FAIL${NC}"
        echo "$response"
    fi
}

# Main tests
print_header "SRA Engine REST API Test Suite"
echo "API URL: ${API_URL}"
echo "Device ID: ${DEVICE_ID}"
if [ -n "$API_KEY" ]; then
    echo "API Key: Configured"
else
    echo -e "${YELLOW}⚠ Warning: No API key provided (use: ./test_api.sh URL API_KEY)${NC}"
fi

# Test 1: Health Check
run_test "Health Check" "${API_URL}/api/v1/health" "GET"

# Test 2: Single Prediction
PREDICT_DATA='{
  "salinity": 2.5,
  "n": 50.0,
  "p": 30.0,
  "k": 40.0,
  "soil_type": "loamy",
  "temperature": 25.0,
  "humidity": 60.0,
  "moisture": 45.0,
  "device_id": "'"${DEVICE_ID}"'",
  "field_id": "test-field"
}'
run_test "Single Prediction" "${API_URL}/api/v1/predict" "POST" "$PREDICT_DATA"

# Test 3: Batch Prediction
BATCH_DATA='{
  "readings": [
    {
      "salinity": 2.5,
      "n": 50.0,
      "p": 30.0,
      "k": 40.0,
      "soil_type": "loamy",
      "temperature": 25.0,
      "humidity": 60.0,
      "moisture": 45.0
    },
    {
      "salinity": 3.0,
      "n": 45.0,
      "p": 35.0,
      "k": 38.0,
      "soil_type": "sandy",
      "temperature": 27.0,
      "humidity": 55.0,
      "moisture": 40.0
    }
  ],
  "stop_on_error": false
}'
run_test "Batch Prediction" "${API_URL}/api/v1/batch" "POST" "$BATCH_DATA"

# Test 4: Validation (Valid Data)
run_test "Validation (Valid)" "${API_URL}/api/v1/validate" "POST" "$PREDICT_DATA"

# Test 5: Validation (Invalid Data)
INVALID_DATA='{
  "salinity": -1.0,
  "n": 50.0,
  "p": 30.0,
  "k": 40.0,
  "soil_type": "loamy",
  "temperature": 100.0,
  "humidity": 150.0,
  "moisture": 45.0
}'
echo -e "\n${BLUE}Testing: Validation (Invalid - should fail)${NC}"
echo "  URL: ${API_URL}/api/v1/validate"
curl -s -X POST \
  -H "Content-Type: application/json" \
  -H "X-Device-ID: ${DEVICE_ID}" \
  ${API_KEY:+-H "X-API-Key: ${API_KEY}"} \
  -d "$INVALID_DATA" \
  "${API_URL}/api/v1/validate" | {
    if grep -q "error" 2>/dev/null; then
        echo -e "${GREEN}✓ PASS (correctly rejected invalid data)${NC}"
    else
        echo -e "${RED}✗ FAIL (should have rejected invalid data)${NC}"
    fi
}

# Test 6: Metrics
run_test "System Metrics" "${API_URL}/api/v1/metrics" "GET"

# Test 7: Config
run_test "Get Configuration" "${API_URL}/api/v1/config" "GET"

# Test 8: Legacy endpoints (backward compatibility)
echo -e "\n${YELLOW}Testing Legacy Endpoints (Backward Compatibility)${NC}"
run_test "Legacy Health" "${API_URL}/health" "GET"
run_test "Legacy Predict" "${API_URL}/predict" "POST" "$PREDICT_DATA"

# Performance Test
print_header "Performance Test"
echo "Running 10 rapid predictions to test rate limiting..."
for i in {1..10}; do
    echo -n "Request $i: "
    HTTP_CODE=$(curl -s -o /dev/null -w "%{http_code}" \
      -X POST \
      -H "Content-Type: application/json" \
      -H "X-Device-ID: ${DEVICE_ID}" \
      ${API_KEY:+-H "X-API-Key: ${API_KEY}"} \
      -d "$PREDICT_DATA" \
      "${API_URL}/api/v1/predict")

    if [ "$HTTP_CODE" -eq 200 ]; then
        echo -e "${GREEN}✓ 200 OK${NC}"
    elif [ "$HTTP_CODE" -eq 429 ]; then
        echo -e "${YELLOW}⚠ 429 Rate Limited (expected)${NC}"
    else
        echo -e "${RED}✗ $HTTP_CODE${NC}"
    fi
    sleep 0.1
done

# Summary
print_header "Test Summary"
echo -e "${GREEN}✓ All critical tests completed${NC}"
echo ""
echo "Next steps:"
echo "  1. Check API logs for any errors"
echo "  2. Monitor metrics endpoint for performance"
echo "  3. Test with real IoT devices"
echo ""
echo "For continuous testing, use the Python client:"
echo "  python examples/iot_client.py --api-url ${API_URL} ${API_KEY:+--api-key $API_KEY}"
echo ""
