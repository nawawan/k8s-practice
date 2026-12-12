#!/usr/bin/env bash
# shellcheck source=/dev/null
source "$PRACTICE_GRADING_LIB"

# A container by name; "reader" may also be a native sidecar (restartable init container).
ctr() { echo "[(.spec.containers[]?), (.spec.initContainers[]? | select(.restartPolicy == \"Always\")) | select(.name == \"$1\")][0]"; }

pod_ready() {
  k get pod log-pod >/dev/null 2>&1 || return 1
  eventually 60 assert_jq pod log-pod '.status.phase == "Running" and any(.status.conditions[]?; .type == "Ready" and .status == "True")'
}

mounts_logs() { # <container>
  assert_jq pod log-pod "
    ([.spec.volumes[]? | select(.emptyDir != null) | .name]) as \$ed
    | $(ctr "$1") | any(.volumeMounts[]?; .mountPath == \"/var/log/app\" and (.name as \$n | any(\$ed[]; . == \$n)))"
}

writer_writes() {
  local n
  n=$(k exec log-pod -c writer -- sh -c 'wc -l < /var/log/app/app.log' 2>/dev/null | tr -d ' ') || return 1
  [[ "${n:-0}" -ge 1 ]] || { log "app.log is empty or missing"; return 1; }
}

reader_streams() {
  _logs() {
    local out
    out=$(k logs log-pod -c reader --tail=5 2>/dev/null)
    # busybox date prints e.g. "Sat Dec 12 11:48:33 UTC 2026"
    grep -Eq '[0-9]{2}:[0-9]{2}:[0-9]{2}' <<<"$out" || { log "reader log: '$out'"; return 1; }
  }
  eventually 20 _logs
}

check 2 "Pod log-pod is running and Ready" pod_ready
check 2 "Volume logs is an emptyDir" \
  assert_jq pod log-pod 'any(.spec.volumes[]?; .name == "logs" and .emptyDir != null)'
check 1 "writer mounts the shared volume at /var/log/app" mounts_logs writer
check 1 "reader mounts the shared volume at /var/log/app" mounts_logs reader
check 2 "writer appends to /var/log/app/app.log" writer_writes
check 2 "reader outputs the log written by writer" reader_streams

finish_checks
