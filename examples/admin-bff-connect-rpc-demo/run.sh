#!/usr/bin/env bash
# Starts the real admin-bff (ADR 0029, Connect-RPC, real authmw.RequireAuth)
# and a static server for vue-demo.html on a different origin, so the two
# are genuinely cross-origin. Not part of any CI pipeline; run manually.
# Starts in the background and returns immediately; stop with ./stop.sh.
#
# Without a real Cognito-issued JWT pasted into the page, GetMe correctly
# returns 401 — that's expected, not a bug in this example.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
HERE="$ROOT/examples/admin-bff-connect-rpc-demo"
DEMO_ORIGIN="http://localhost:5500"
PID_FILE="$HERE/.run.pids"
BIN="$HERE/.admin-bff-bin"

if [ -f "$PID_FILE" ]; then
  echo "already running (found $PID_FILE). Run ./stop.sh first." >&2
  exit 1
fi

(cd "$ROOT/services/admin-bff" && go build -o "$BIN" ./cmd/admin-bff)

COGNITO_REGION="${COGNITO_REGION:-ap-northeast-1}" \
COGNITO_USER_POOL_ID="${COGNITO_USER_POOL_ID:-ap-northeast-1_example}" \
USER_SERVICE_URL="${USER_SERVICE_URL:-http://localhost:9999}" \
ADMIN_UI_ORIGIN="$DEMO_ORIGIN" \
nohup "$BIN" >"$HERE/admin-bff.log" 2>&1 &
ADMIN_BFF_PID=$!

cd "$HERE"
nohup python3 -m http.server 5500 >"$HERE/static.log" 2>&1 &
STATIC_PID=$!

echo "$ADMIN_BFF_PID $STATIC_PID" >"$PID_FILE"

sleep 1
echo "admin-bff:   http://localhost:8080 (ADMIN_UI_ORIGIN=$DEMO_ORIGIN) — log: $HERE/admin-bff.log"
echo "demo page:   $DEMO_ORIGIN/vue-demo.html — log: $HERE/static.log"
echo "stop with:   ./stop.sh"
