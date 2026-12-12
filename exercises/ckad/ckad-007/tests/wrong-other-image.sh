#!/usr/bin/env bash
# Rolls forward to a different working image instead of rolling back.
set -euo pipefail
ns="$PRACTICE_NAMESPACE"
kubectl -n "$ns" set image deployment/frontend nginx=nginx:1.26-alpine
kubectl -n "$ns" patch deployment frontend -p '{"spec":{"strategy":{"rollingUpdate":{"maxSurge":"50%","maxUnavailable":"25%"}}}}'
