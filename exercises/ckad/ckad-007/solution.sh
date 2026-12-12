#!/usr/bin/env bash
set -euo pipefail
ns="$PRACTICE_NAMESPACE"
kubectl -n "$ns" rollout undo deployment/frontend
kubectl -n "$ns" patch deployment frontend -p '{"spec":{"strategy":{"rollingUpdate":{"maxSurge":1,"maxUnavailable":0}}}}'
