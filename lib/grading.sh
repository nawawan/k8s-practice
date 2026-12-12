# shellcheck shell=bash
# Optional grading helpers for verify.sh.
#
#   source "$PRACTICE_GRADING_LIB"
#   check 2 "Deployment exists" k get deployment web
#   check 3 "3 replicas are ready" eventually 60 assert_jsonpath deployment web '{.status.readyReplicas}' 3
#   finish_checks
#
# Exit-code convention of a check command:
#   0          -> pass
#   3          -> error (grading problem, e.g. a probe pod could not start)
#   any other  -> fail
#
# All diagnostic output goes to stderr; stdout is reserved for the JSON result
# printed by finish_checks. Requires bash (3.2+), kubectl and jq.
# The library installs an EXIT trap that deletes grader pods; if verify.sh
# needs its own EXIT trap, call _cleanup_grader_pods from it.

set -uo pipefail

: "${PRACTICE_NAMESPACE:?PRACTICE_NAMESPACE is not set}"
: "${KUBECONFIG:?KUBECONFIG is not set}"

PRACTICE_ERROR=3
GRADER_LABEL="practice.k8s.io/grader"
GRADER_IMAGE="${GRADER_IMAGE:-busybox:1.36}"
_CHECKS=()
# grader_pod usually runs in a $(...) subshell, so other namespaces used for
# grader pods are recorded in a file rather than a variable.
_GRADER_NS_FILE=$(mktemp "${TMPDIR:-/tmp}/practice-grader.XXXXXX")
echo "$PRACTICE_NAMESPACE" >"$_GRADER_NS_FILE"

# kubectl in the exercise namespace.
k() { kubectl --kubeconfig "$KUBECONFIG" -n "$PRACTICE_NAMESPACE" --request-timeout=20s "$@"; }

log() { echo "[verify] $*" >&2; }

# check <points> <name> <command...>
check() {
  local points=$1 name=$2 rc
  shift 2
  log "--- $name"
  "$@" >&2
  rc=$?
  local status=fail got=0
  if [[ $rc -eq 0 ]]; then status=pass; got=$points
  elif [[ $rc -eq $PRACTICE_ERROR ]]; then status=error
  fi
  log "=> $status (exit $rc)"
  _CHECKS+=("$(jq -cn --arg n "$name" --arg s "$status" --argjson p "$got" --argjson m "$points" \
    '{name:$n,status:$s,points:$p,max_points:$m}')")
}

# Print the JSON result for the CLI. Call once, at the end of verify.sh.
finish_checks() {
  if [[ ${#_CHECKS[@]} -eq 0 ]]; then
    echo '{"checks":[]}'
  else
    printf '%s\n' "${_CHECKS[@]}" | jq -cs '{checks: .}'
  fi
}

# eventually <seconds> <command...>: retry every 2s until success or timeout.
# An error (exit 3) is returned immediately.
eventually() {
  local timeout=$1 rc
  shift
  local deadline=$((SECONDS + timeout))
  while true; do
    "$@"
    rc=$?
    [[ $rc -eq 0 || $rc -eq $PRACTICE_ERROR ]] && return $rc
    (( SECONDS >= deadline )) && return $rc
    sleep 2
  done
}

# consistently <seconds> <command...>: command must succeed for the whole period.
consistently() {
  local duration=$1 rc
  shift
  local deadline=$((SECONDS + duration))
  while true; do
    "$@" || return $?
    (( SECONDS >= deadline )) && return 0
    sleep 2
  done
}

# jp <resource> <name> <jsonpath>: print a field (empty if missing).
jp() { k get "$1" "$2" -o "jsonpath=$3" 2>/dev/null; }

# assert_eq <actual> <expected>
assert_eq() {
  if [[ "$1" == "$2" ]]; then return 0; fi
  log "expected '$2', got '$1'"
  return 1
}

# assert_jsonpath <resource> <name> <jsonpath> <expected>
assert_jsonpath() {
  local v
  v=$(jp "$1" "$2" "$3") || { log "$1/$2 not found"; return 1; }
  assert_eq "$v" "$4"
}

# assert_jq <resource> <name> <jq-filter>: the filter must evaluate to true.
assert_jq() {
  local json
  json=$(k get "$1" "$2" -o json 2>/dev/null) || { log "$1/$2 not found"; return 1; }
  if jq -e "$3" >/dev/null <<<"$json"; then return 0; fi
  log "condition not met on $1/$2: $3"
  return 1
}

_cleanup_grader_pods() {
  local ns
  for ns in $(sort -u "$_GRADER_NS_FILE"); do
    kubectl --kubeconfig "$KUBECONFIG" -n "$ns" delete pod -l "$GRADER_LABEL=true" \
      --ignore-not-found --grace-period=0 --force --wait=true --timeout=60s >/dev/null 2>&1 || true
  done
  rm -f "$_GRADER_NS_FILE"
}
trap _cleanup_grader_pods EXIT

# grader_pod <labels> [namespace]: start a throwaway busybox pod with the given
# extra labels (e.g. "role=api"), wait until it is Ready, print its name.
# Returns 3 (error) if the pod cannot start. Pods are deleted when verify.sh exits.
grader_pod() {
  local labels=${1:-} ns=${2:-$PRACTICE_NAMESPACE}
  local name="grader-$(LC_ALL=C tr -dc 'a-z0-9' </dev/urandom | head -c 8)"
  local all="$GRADER_LABEL=true"
  [[ -n "$labels" ]] && all="$all,$labels"
  echo "$ns" >>"$_GRADER_NS_FILE"
  if ! kubectl --kubeconfig "$KUBECONFIG" -n "$ns" run "$name" --image="$GRADER_IMAGE" \
      --restart=Never --labels="$all" --command -- sleep 600 >/dev/null 2>&1; then
    log "could not create grader pod in $ns"
    return $PRACTICE_ERROR
  fi
  if ! kubectl --kubeconfig "$KUBECONFIG" -n "$ns" wait --for=condition=Ready "pod/$name" --timeout=90s >/dev/null 2>&1; then
    log "grader pod $name did not become Ready"
    return $PRACTICE_ERROR
  fi
  echo "$name"
}

# http_ok <pod> <url> [namespace]: HTTP GET from inside <pod> succeeds (3s timeout).
http_ok() {
  local pod=$1 url=$2 ns=${3:-$PRACTICE_NAMESPACE}
  kubectl --kubeconfig "$KUBECONFIG" -n "$ns" exec "$pod" -- wget -q -T 3 -O /dev/null "$url" >/dev/null 2>&1
}

# http_body <pod> <url> [namespace]: print the response body.
http_body() {
  local pod=$1 url=$2 ns=${3:-$PRACTICE_NAMESPACE}
  kubectl --kubeconfig "$KUBECONFIG" -n "$ns" exec "$pod" -- wget -q -T 3 -O - "$url" 2>/dev/null
}

# http_blocked <pod> <url> [namespace]: HTTP GET from <pod> fails.
http_blocked() { ! http_ok "$@"; }
