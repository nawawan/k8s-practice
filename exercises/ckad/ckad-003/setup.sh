#!/usr/bin/env bash
set -euo pipefail
kubectl -n "$PRACTICE_NAMESPACE" rollout status deployment/api --timeout=180s
