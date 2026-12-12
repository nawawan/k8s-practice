#!/usr/bin/env bash
set -euo pipefail
kubectl -n "$PRACTICE_NAMESPACE" rollout status deployment/shop --timeout=180s
# Remember the original Deployment spec to detect changes.
kubectl -n "$PRACTICE_NAMESPACE" get deployment shop -o json | jq -S '.spec.template' >"$PRACTICE_STATE_DIR/shop-template.json"
