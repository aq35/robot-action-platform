#!/usr/bin/env bash
# Starts the real admin-bff (ADR 0029, Connect-RPC, real authmw.RequireAuth)
# and a static server for vue-demo.html on a different origin, so the two
# are genuinely cross-origin. Not part of any CI pipeline; run manually.
#
# Without a real Cognito-issued JWT pasted into the page, GetMe correctly
# returns 401 — that's expected, not a bug in this example.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DEMO_ORIGIN="http://localhost:5500"

cleanup() {
  kill "$ADMIN_BFF_PID" "$STATIC_PID" 2>/dev/null || true
}
trap cleanup EXIT

cd "$ROOT/services/admin-bff"
COGNITO_REGION="${COGNITO_REGION:-ap-northeast-1}" \
COGNITO_USER_POOL_ID="${COGNITO_USER_POOL_ID:-ap-northeast-1_example}" \
USER_SERVICE_URL="${USER_SERVICE_URL:-http://localhost:9999}" \
ADMIN_UI_ORIGIN="$DEMO_ORIGIN" \
go run ./cmd/admin-bff &
ADMIN_BFF_PID=$!

cd "$ROOT/examples/admin-bff-connect-rpc-demo"
python3 -m http.server 5500 &
STATIC_PID=$!

sleep 2
echo "admin-bff:   http://localhost:8080 (ADMIN_UI_ORIGIN=$DEMO_ORIGIN)"
echo "demo page:   $DEMO_ORIGIN/vue-demo.html"
echo "Ctrl-C to stop both."
wait
