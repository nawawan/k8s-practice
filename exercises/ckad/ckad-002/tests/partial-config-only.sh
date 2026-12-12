#!/usr/bin/env bash
# ConfigMap and Secret only, no Pod.
set -euo pipefail
kubectl -n "$PRACTICE_NAMESPACE" create configmap app-config --from-literal=APP_MODE=production --from-literal=APP_PORT=8080
kubectl -n "$PRACTICE_NAMESPACE" create secret generic app-secret --from-literal=DB_PASSWORD=s3cr3t-pass
