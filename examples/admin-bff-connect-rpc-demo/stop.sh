#!/usr/bin/env bash
# Stops what ./run.sh started.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
PID_FILE="$HERE/.run.pids"

if [ ! -f "$PID_FILE" ]; then
  echo "not running (no $PID_FILE)." >&2
  exit 0
fi

read -r MOCK_PID ADMIN_BFF_PID STATIC_PID <"$PID_FILE"
kill "$MOCK_PID" "$ADMIN_BFF_PID" "$STATIC_PID" 2>/dev/null || true
rm -f "$PID_FILE" "$HERE/.admin-bff-bin" "$HERE/.mock-oidc-bin"
echo "stopped."
