#!/usr/bin/env bash
# Imperative CronJob without the policy settings, hourly schedule.
set -euo pipefail
kubectl -n "$PRACTICE_NAMESPACE" create cronjob report --image=busybox:1.36 --schedule="0 * * * *" -- echo report-generated
kubectl -n "$PRACTICE_NAMESPACE" create job report-manual --from=cronjob/report
