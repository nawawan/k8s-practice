#!/usr/bin/env bash
# Runs as the right user but nothing else is hardened.
set -euo pipefail
cat <<'YAML' | kubectl apply -n "$PRACTICE_NAMESPACE" -f -
apiVersion: v1
kind: ServiceAccount
metadata:
  name: app-sa
---
apiVersion: v1
kind: Pod
metadata:
  name: secure-app
spec:
  serviceAccountName: app-sa
  securityContext:
    runAsUser: 1000
    runAsGroup: 3000
  containers:
    - name: app
      image: busybox:1.36
      command: ["sleep", "3600"]
YAML
