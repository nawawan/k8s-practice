#!/usr/bin/env bash
# shellcheck source=/dev/null
source "$PRACTICE_GRADING_LIB"

svc_port() { assert_jq service shop-svc '[.spec.ports[].port] | any(.[]; . == 80)'; }

endpoints_ok() {
  local want
  want=$(k get pods -l app=shop,tier=frontend -o json | jq '[.items[] | select(.metadata.deletionTimestamp == null) | .status.podIP] | sort')
  _eps() {
    local got
    got=$(k get endpointslices -l kubernetes.io/service-name=shop-svc -o json \
      | jq '[.items[] | select(any(.ports[]?; .port == 80)) | .endpoints[]? | select(.conditions.ready) | .addresses[]] | sort')
    [[ "$got" == "$want" && "$want" != "[]" ]] || { log "ready endpoints $got, shop pods $want"; return 1; }
  }
  eventually 20 _eps
}

http_ok_via_service() {
  local pod body
  pod=$(grader_pod) || return 3
  _get() {
    body=$(http_body "$pod" "http://shop-svc.$PRACTICE_NAMESPACE.svc.cluster.local/")
    [[ "$body" == *"shop-frontend OK"* ]] || { log "unexpected response: '$body'"; return 1; }
  }
  eventually 20 _get
}

deployment_unchanged() {
  local saved="$PRACTICE_STATE_DIR/shop-template.json"
  [[ -f "$saved" ]] || { log "setup state missing"; return 3; }
  local now
  now=$(k get deployment shop -o json 2>/dev/null | jq -S '.spec.template') || return 1
  [[ "$now" == "$(cat "$saved")" ]] || { log "Deployment shop pod template was modified"; return 1; }
  assert_jsonpath deployment shop '{.spec.replicas}' 2
}

check 2 "Service shop-svc exists with port 80" svc_port
check 3 "Service endpoints are exactly the ready shop Pods" endpoints_ok
check 3 "HTTP request via shop-svc reaches the shop page" http_ok_via_service
check 2 "Deployment shop is unchanged" deployment_unchanged

finish_checks
