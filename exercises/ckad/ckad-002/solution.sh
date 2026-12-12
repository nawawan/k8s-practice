#!/usr/bin/env bash
set -euo pipefail
kubectl apply -n "$PRACTICE_NAMESPACE" -f solution.yaml
