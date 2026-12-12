#!/usr/bin/env bash
set -euo pipefail
kubectl -n "$PRACTICE_NAMESPACE" get service orders -o json | jq -S '.spec | {selector, ports}' >"$PRACTICE_STATE_DIR/service.json"
