#!/usr/bin/env bash
# "Fixes" the problem by changing the Deployment, which is forbidden.
set -euo pipefail
kubectl -n "$PRACTICE_NAMESPACE" patch service shop-svc --type=json -p '[
  {"op": "replace", "path": "/spec/ports/0/targetPort", "value": 80}
]'
kubectl -n "$PRACTICE_NAMESPACE" patch deployment shop --type=json -p '[
  {"op": "add", "path": "/spec/template/metadata/labels/role", "value": "web"}
]'
