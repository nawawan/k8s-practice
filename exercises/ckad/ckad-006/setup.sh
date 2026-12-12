#!/usr/bin/env bash
set -euo pipefail
ns="$PRACTICE_NAMESPACE"
kubectl -n "$ns" rollout status deployment/db --timeout=180s
kubectl -n "$ns" rollout status deployment/cache --timeout=180s
kubectl -n "$ns" wait --for=condition=Ready pod/api pod/web --timeout=180s
