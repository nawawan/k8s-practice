#!/usr/bin/env bash
# Everything right except the image tag.
set -euo pipefail
sed 's/nginx:1.27-alpine/nginx:1.26-alpine/' solution.yaml | kubectl apply -n "$PRACTICE_NAMESPACE" -f -
