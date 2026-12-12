#!/usr/bin/env bash
set -euo pipefail
kubectl apply -n "$PRACTICE_NAMESPACE" -f solution.yaml
kubectl -n "$PRACTICE_NAMESPACE" create job report-manual --from=cronjob/report
