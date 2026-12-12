#!/usr/bin/env bash
# Hardened, but runs as the default ServiceAccount with root group.
set -euo pipefail
sed -e 's/serviceAccountName: app-sa/serviceAccountName: default/' -e 's/runAsGroup: 3000/runAsGroup: 0/' solution.yaml \
  | kubectl apply -n "$PRACTICE_NAMESPACE" -f -
