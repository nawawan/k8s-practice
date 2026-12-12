#!/usr/bin/env bash
# Values hard-coded in the Pod instead of being referenced.
set -euo pipefail
kubectl -n "$PRACTICE_NAMESPACE" create configmap app-config --from-literal=APP_MODE=production --from-literal=APP_PORT=8080
kubectl -n "$PRACTICE_NAMESPACE" create secret generic app-secret --from-literal=DB_PASSWORD=s3cr3t-pass
kubectl -n "$PRACTICE_NAMESPACE" run app --image=busybox:1.36 \
  --env=APP_MODE=production --env=DB_PASSWORD=s3cr3t-pass --command -- sleep 3600
