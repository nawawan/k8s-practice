#!/usr/bin/env bash
# Readiness probe on a port nothing listens on: Pods never become Ready.
set -euo pipefail
kubectl -n "$PRACTICE_NAMESPACE" patch deployment api --type=strategic -p '
spec:
  template:
    spec:
      containers:
        - name: nginx
          readinessProbe:
            httpGet:
              path: /
              port: 8080
            periodSeconds: 5
          livenessProbe:
            tcpSocket:
              port: 80
            initialDelaySeconds: 10
'
