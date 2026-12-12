#!/usr/bin/env bash
set -euo pipefail
kubectl -n "$PRACTICE_NAMESPACE" patch service shop-svc --type=json -p '[
  {"op": "replace", "path": "/spec/selector", "value": {"app": "shop", "tier": "frontend"}},
  {"op": "replace", "path": "/spec/ports/0/targetPort", "value": 80}
]'
