#!/usr/bin/env bash
# shellcheck source=/dev/null
source "$PRACTICE_GRADING_LIB"

# Connectivity is tested against the Service ClusterIPs, so a DNS problem
# cannot be mistaken for a blocked connection.
svc_url() { local ip; ip=$(jp service "$1" '{.spec.clusterIP}'); [[ -n "$ip" ]] && echo "http://$ip:80/"; }

ready_endpoint() { # <service>
  k get endpointslices -l "kubernetes.io/service-name=$1" -o json 2>/dev/null \
    | jq -e '[.items[].endpoints[]? | select(.conditions.ready)] | length > 0' >/dev/null
}

db_running() {
  eventually 30 assert_jq deployment db '.status.readyReplicas >= 1' && ready_endpoint db \
    || { log "db has no ready endpoint"; return 1; }
}

POD_API="" POD_WEB="" POD_OTHER=""
start_probes() {
  POD_API=$(grader_pod "role=api") && POD_WEB=$(grader_pod "role=web") && POD_OTHER=$(grader_pod "")
}

allowed() { # <pod> <service>
  [[ -n "$1" ]] || return 3
  local url; url=$(svc_url "$2") || { log "service $2 missing"; return 1; }
  eventually 30 http_ok "$1" "$url"
}

# Blocked only counts when the target itself is healthy; otherwise "no answer"
# would be indistinguishable from "denied".
blocked() { # <pod> <service>
  [[ -n "$1" ]] || return 3
  ready_endpoint "$2" || { log "$2 is not running; cannot judge the policy"; return 1; }
  local url; url=$(svc_url "$2") || return 1
  eventually 30 http_blocked "$1" "$url" && consistently 6 http_blocked "$1" "$url"
}

policy_selects_db() {
  assert_jq networkpolicy db-policy '.spec.podSelector.matchLabels.app == "db" and (.spec.policyTypes // ["Ingress"] | any(.[]; . == "Ingress"))'
}

start_probes || log "could not start probe pods"

check 1 "NetworkPolicy db-policy selects app=db for Ingress" policy_selects_db
check 1 "db is running" db_running
check 3 "role=api Pods can reach db on port 80" allowed "$POD_API" db
check 2 "role=web Pods cannot reach db" blocked "$POD_WEB" db
check 1 "Pods without role label cannot reach db" blocked "$POD_OTHER" db
check 2 "Traffic to cache is unaffected" allowed "$POD_WEB" cache

finish_checks
