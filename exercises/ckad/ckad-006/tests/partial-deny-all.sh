#!/usr/bin/env bash
# Denies everything to db, including role=api.
set -euo pipefail
cat <<'YAML' | kubectl apply -n "$PRACTICE_NAMESPACE" -f -
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata:
  name: db-policy
spec:
  podSelector:
    matchLabels:
      app: db
  policyTypes: [Ingress]
YAML
