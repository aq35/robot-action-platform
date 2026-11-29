#!/usr/bin/env bash
# Starts three things in the background and returns immediately:
#   - mock-oidc: a throwaway self-signed OIDC provider (local testing only)
#   - admin-bff: the real binary (ADR 0029, Connect-RPC, real
#     authmw.RequireAuth — pointed at mock-oidc via MOCK_OIDC_ISSUER instead
#     of a real Cognito User Pool)
#   - a static server for vue-demo.html, on a different origin from
#     admin-bff, so the two are genuinely cross-origin
# Not part of any CI pipeline; run manually. Stop with ./stop.sh.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
HERE="$ROOT/examples/admin-bff-connect-rpc-demo"
DEMO_ORIGIN="http://localhost:5500"
MOCK_ISSUER="http://localhost:9091"
PID_FILE="$HERE/.run.pids"
ADMIN_BIN="$HERE/.admin-bff-bin"
MOCK_BIN="$HERE/.mock-oidc-bin"

if [ -f "$PID_FILE" ]; then
  echo "already running (found $PID_FILE). Run ./stop.sh first." >&2
  exit 1
fi

(cd "$ROOT/examples/admin-bff-connect-rpc-demo/mock-oidc" && GOWORK=off go build -o "$MOCK_BIN" .)
(cd "$ROOT/services/admin-bff" && go build -o "$ADMIN_BIN" ./cmd/admin-bff)

MOCK_OIDC_ISSUER="$MOCK_ISSUER" MOCK_OIDC_UI_ORIGIN="$DEMO_ORIGIN" \
nohup "$MOCK_BIN" >"$HERE/mock-oidc.log" 2>&1 &
MOCK_PID=$!

USER_SERVICE_URL="${USER_SERVICE_URL:-http://localhost:9999}" \
MOCK_OIDC_ISSUER="$MOCK_ISSUER" \
ADMIN_UI_ORIGIN="$DEMO_ORIGIN" \
nohup "$ADMIN_BIN" >"$HERE/admin-bff.log" 2>&1 &
ADMIN_BFF_PID=$!

cd "$HERE"
nohup python3 -m http.server 5500 >"$HERE/static.log" 2>&1 &
STATIC_PID=$!

echo "$MOCK_PID $ADMIN_BFF_PID $STATIC_PID" >"$PID_FILE"

sleep 1
echo "mock-oidc:   $MOCK_ISSUER — log: $HERE/mock-oidc.log"
echo "admin-bff:   http://localhost:8080 (MOCK_OIDC_ISSUER=$MOCK_ISSUER, ADMIN_UI_ORIGIN=$DEMO_ORIGIN) — log: $HERE/admin-bff.log"
echo "demo page:   $DEMO_ORIGIN/vue-demo.html — log: $HERE/static.log"
echo "stop with:   ./stop.sh"
