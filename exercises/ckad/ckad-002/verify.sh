#!/usr/bin/env bash
# shellcheck source=/dev/null
source "$PRACTICE_GRADING_LIB"

pod_ready() {
  k get pod app >/dev/null 2>&1 || return 1
  eventually 60 assert_jq pod app '.status.phase == "Running" and any(.status.conditions[]?; .type == "Ready" and .status == "True")'
}

# The variable must be injected from the given object, either per key or via envFrom.
env_from() { # <var> <configMapKeyRef|secretKeyRef> <configMapRef|secretRef> <object>
  assert_jq pod app "
    .spec.containers[0] as \$c
    | ([(\$c.env[]? | select(.name == \"$1\") | .valueFrom.$2.name), (\$c.envFrom[]? | .$3.name)]
       | any(.[]; . == \"$4\"))
      and ([\$c.env[]? | select(.name == \"$1\") | has(\"value\")] | any | not)"
}

env_value() { # <var> <expected>
  local v
  v=$(k exec app -- printenv "$1" 2>/dev/null) || { log "cannot exec into pod app"; return 1; }
  assert_eq "$v" "$2"
}

check_env() { env_from "$1" "$2" "$3" "$4" && env_value "$1" "$5"; }

mounted_file() {
  local v
  v=$(k exec app -- cat /etc/app/APP_PORT 2>/dev/null) || { log "/etc/app/APP_PORT not readable"; return 1; }
  assert_eq "$v" "8080"
}

check 2 "ConfigMap app-config has the required data" \
  assert_jq configmap app-config '.data.APP_MODE == "production" and .data.APP_PORT == "8080"'
check 2 "Secret app-secret has the required data" \
  assert_jq secret app-secret '.type == "Opaque" and (.data.DB_PASSWORD | @base64d) == "s3cr3t-pass"'
check 1 "Pod app is running" pod_ready
check 2 "APP_MODE is provided by ConfigMap app-config" \
  check_env APP_MODE configMapKeyRef configMapRef app-config production
check 2 "DB_PASSWORD is provided by Secret app-secret" \
  check_env DB_PASSWORD secretKeyRef secretRef app-secret s3cr3t-pass
check 1 "ConfigMap is mounted at /etc/app" mounted_file

finish_checks
