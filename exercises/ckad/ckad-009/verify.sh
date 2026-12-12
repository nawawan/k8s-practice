#!/usr/bin/env bash
# shellcheck source=/dev/null
source "$PRACTICE_GRADING_LIB"

pod_running() {
  k get pod secure-app >/dev/null 2>&1 || return 1
  eventually 60 assert_jq pod secure-app '.status.phase == "Running" and any(.status.conditions[]?; .type == "Ready" and .status == "True")'
}

in_pod() { k exec secure-app -- "$@" 2>/dev/null; }

uses_sa() {
  k get serviceaccount app-sa >/dev/null 2>&1 || { log "ServiceAccount app-sa not found"; return 1; }
  assert_jsonpath pod secure-app '{.spec.serviceAccountName}' app-sa && pod_running
}

no_token() {
  pod_running || return 1
  in_pod test ! -e /var/run/secrets/kubernetes.io/serviceaccount/token \
    || { log "service account token is mounted"; return 1; }
}

uid_is() { local v; v=$(in_pod id -u) || return 1; assert_eq "$v" 1000; }
gid_is() { local v; v=$(in_pod id -g) || return 1; assert_eq "$v" 3000; }

# /tmp is world-writable in busybox, so a failed write proves the read-only root fs.
read_only_root() {
  pod_running || return 1
  if in_pod touch /tmp/.grader-probe; then
    in_pod rm -f /tmp/.grader-probe
    log "root filesystem is writable"
    return 1
  fi
}

hardened() {
  assert_jq pod secure-app '.spec.containers[0].securityContext as $s
    | $s.allowPrivilegeEscalation == false
      and ([$s.capabilities.drop[]? | ascii_upcase] | any(.[]; . == "ALL"))'
}

check 2 "Pod secure-app runs as ServiceAccount app-sa" uses_sa
check 2 "Service account token is not mounted" no_token
check 2 "Processes run as UID 1000" uid_is
check 1 "Processes run as GID 3000" gid_is
check 2 "Root filesystem is read-only" read_only_root
check 1 "Privilege escalation disabled and all capabilities dropped" hardened

finish_checks
