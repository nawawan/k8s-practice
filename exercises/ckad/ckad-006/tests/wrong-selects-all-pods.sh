#!/usr/bin/env bash
# Applies the restriction to every Pod in the namespace, breaking cache.
set -euo pipefail
cat <<'YAML' | kubectl apply -n "$PRACTICE_NAMESPACE" -f -
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata:
  name: db-policy
spec:
  podSelector: {}
  policyTypes: [Ingress]
  ingress:
    - from:
        - podSelector:
            matchLabels:
              role: api
      ports:
        - protocol: TCP
          port: 80
YAML
