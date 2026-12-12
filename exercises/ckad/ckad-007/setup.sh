#!/usr/bin/env bash
set -euo pipefail
ns="$PRACTICE_NAMESPACE"
kubectl -n "$ns" rollout status deployment/frontend --timeout=180s
# A broken update: this tag does not exist.
kubectl -n "$ns" set image deployment/frontend nginx=nginx:1.27-alpine-rc0
kubectl -n "$ns" annotate deployment/frontend kubernetes.io/change-cause="update nginx image" --overwrite
