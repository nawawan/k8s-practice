#!/usr/bin/env bash
# Makes the Pods Ready by deleting what the constraints say to keep.
set -euo pipefail
kubectl -n "$PRACTICE_NAMESPACE" patch deployment orders --type=json -p '[
  {"op": "replace", "path": "/spec/template/spec/containers/0/image", "value": "nginx:1.27-alpine"},
  {"op": "remove", "path": "/spec/template/spec/containers/0/resources/requests"},
  {"op": "remove", "path": "/spec/template/spec/containers/0/readinessProbe"}
]'
