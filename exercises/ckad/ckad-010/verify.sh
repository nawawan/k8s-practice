#!/usr/bin/env bash
# shellcheck source=/dev/null
source "$PRACTICE_GRADING_LIB"

all_ready() {
  k get deployment orders >/dev/null 2>&1 || return 1
  eventually 90 assert_jq deployment orders '
    .spec.replicas == 3 and .status.observedGeneration == .metadata.generation
    and .status.updatedReplicas == 3 and .status.readyReplicas == 3
    and .status.replicas == 3 and (.status.unavailableReplicas // 0) == 0'
}

http_via_service() {
  local pod
  pod=$(grader_pod) || return 3
  _get() {
    local body
    body=$(http_body "$pod" "http://orders.$PRACTICE_NAMESPACE.svc.cluster.local/")
    [[ "$body" == *nginx* ]] || { log "unexpected response: '$body'"; return 1; }
  }
  eventually 20 _get
}

probe_kept() {
  assert_jq deployment orders '[.spec.template.spec.containers[] | .readinessProbe | select(. != null)] | length >= 1'
}

requests_kept() {
  assert_jq deployment orders '[.spec.template.spec.containers[] | .resources.requests | (.cpu != null and .memory != null)] | all'
}

unchanged() {
  local saved="$PRACTICE_STATE_DIR/service.json" now
  [[ -f "$saved" ]] || { log "setup state missing"; return 3; }
  now=$(k get service orders -o json 2>/dev/null | jq -S '.spec | {selector, ports}') || return 1
  [[ "$now" == "$(cat "$saved")" ]] || { log "Service orders was modified"; return 1; }
  assert_jq deployment orders '.spec.replicas == 3 and .spec.template.metadata.labels == {"app": "orders"}'
}

check 3 "All 3 replicas are Ready" all_ready
check 3 "Service orders answers HTTP requests" http_via_service
check 1 "Readiness probe is still configured" probe_kept
check 1 "Resource requests are still configured" requests_kept
check 2 "Replicas, labels and Service are unchanged" unchanged

finish_checks
