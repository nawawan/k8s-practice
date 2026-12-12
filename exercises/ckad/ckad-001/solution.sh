#!/usr/bin/env bash
# Applies the model answer (used by the automated exercise tests).
set -euo pipefail
kubectl apply -n "$PRACTICE_NAMESPACE" -f solution.yaml
