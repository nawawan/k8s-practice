#!/usr/bin/env bash
# shellcheck source=/dev/null
source "$PRACTICE_GRADING_LIB"

C='.spec.template.spec.containers[] | select(.name == "nginx")'
PORT80='(.port == 80 or .port == "http")'

rolled_out() {
  k get deployment api >/dev/null 2>&1 || return 1
  eventually 90 assert_jq deployment api '
    .spec.replicas == 2 and .status.observedGeneration == .metadata.generation
    and .status.updatedReplicas == 2 and .status.readyReplicas == 2
    and (.status.unavailableReplicas // 0) == 0 and .status.replicas == 2'
}

check 3 "Readiness probe: HTTP GET / on port 80" \
  assert_jq deployment api "[$C | .readinessProbe.httpGet | select(. != null) | ((.path // \"/\") == \"/\" and $PORT80)] == [true]"
check 1 "Readiness probe runs every 5 seconds" \
  assert_jq deployment api "[$C | .readinessProbe.periodSeconds] == [5]"
check 3 "Liveness probe: TCP on port 80" \
  assert_jq deployment api "[$C | .livenessProbe.tcpSocket | select(. != null) | $PORT80] == [true]"
check 1 "Liveness probe starts after 10 seconds" \
  assert_jq deployment api "[$C | .livenessProbe.initialDelaySeconds] == [10]"
check 1 "Image unchanged" \
  assert_jq deployment api "[$C | .image] == [\"nginx:1.27-alpine\"]"
check 1 "Rollout complete with 2 Ready replicas" rolled_out

finish_checks
