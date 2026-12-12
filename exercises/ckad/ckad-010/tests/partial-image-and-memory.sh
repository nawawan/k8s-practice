#!/usr/bin/env bash
# Pods run but never become Ready.
set -euo pipefail
kubectl -n "$PRACTICE_NAMESPACE" patch deployment orders --type=json -p '[
  {"op": "replace", "path": "/spec/template/spec/containers/0/image", "value": "nginx:1.27-alpine"},
  {"op": "replace", "path": "/spec/template/spec/containers/0/resources/requests/memory", "value": "64Mi"}
]'
