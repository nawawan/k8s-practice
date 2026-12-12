#!/usr/bin/env bash
# Deployment created imperatively without replicas, port or requests.
set -euo pipefail
kubectl -n "$PRACTICE_NAMESPACE" create deployment web --image=nginx:1.27-alpine
