#!/usr/bin/env bash
set -euo pipefail
# setup.yaml must already be applied.
kubectl get configmap from-setup-yaml >/dev/null
echo "setup ran in $PWD" >"$PRACTICE_STATE_DIR/setup-marker"
