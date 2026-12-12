#!/usr/bin/env bash
# Regression tests for exercise packages, run against the practice cluster.
#
#   tests/exercises/run.sh [--exercises-dir DIR] [ID...]
#
# For every exercise:
#   1. it can be initialised (practice start)
#   2. the unsolved state is graded below full marks, without errors
#   3. tests/partial-*.sh   -> 0 < score < max   (after a reset each)
#      tests/wrong-*.sh     -> score < max
#   4. solution.sh          -> full marks, and grading again gives the same result
#   5. no grader pods are left behind
#   6. reset restores the initial state (same score as step 2)
#
# Uses a separate PRACTICE_HOME so the user's session and history are untouched.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
PRACTICE=${PRACTICE:-$ROOT/target/debug/practice}
EXDIR=$ROOT/exercises
if [[ "${1:-}" == "--exercises-dir" ]]; then EXDIR=$(cd "$2" && pwd); shift 2; fi

KUBECONFIG_SRC=${PRACTICE_KUBECONFIG:-$ROOT/.practice/kubeconfig}
[[ -f "$KUBECONFIG_SRC" ]] || { echo "kubeconfig not found; run 'practice cluster create'" >&2; exit 1; }
TEST_HOME=$(mktemp -d "${TMPDIR:-/tmp}/practice-test.XXXXXX")
trap 'rm -rf "$TEST_HOME"' EXIT
cp "$KUBECONFIG_SRC" "$TEST_HOME/kubeconfig"
export PRACTICE_HOME=$TEST_HOME
export KUBECONFIG=$TEST_HOME/kubeconfig

p() { "$PRACTICE" --exercises-dir "$EXDIR" "$@"; }

FAILURES=()
fail() { echo "    FAIL: $*"; FAILURES+=("$CURRENT: $*"); }
ok() { echo "    ok: $*"; }

# Prints "score max" or fails the test on a grading error.
grade() {
  local out
  out=$(p verify --json 2>/dev/null) || true
  if ! jq -e '.has_error == false' >/dev/null 2>&1 <<<"$out"; then
    fail "grading error: $out"
    echo "-1 -1"
    return
  fi
  jq -r '"\(.score) \(.max_score)"' <<<"$out"
}

run_aux() { # <exercise dir> <script>
  (cd "$1" && PRACTICE_NAMESPACE="practice-$CURRENT" PRACTICE_EXERCISE_ID="$CURRENT" \
     PRACTICE_EXERCISE_DIR="$1" bash "$2") >/dev/null 2>&1
}

leftover_grader_pods() {
  kubectl get pods -A -l practice.k8s.io/grader=true -o name 2>/dev/null
}

if [[ $# -gt 0 ]]; then
  IDS=("$@")
else
  IDS=()
  while read -r id _; do IDS+=("$id"); done < <(p list | tail -n +2)
fi

for CURRENT in "${IDS[@]}"; do
  echo "== $CURRENT"
  DIR=$(p show "$CURRENT" >/dev/null && find "$EXDIR" -type d -name "$CURRENT" | head -1)
  p finish --discard >/dev/null 2>&1 || true

  if ! p start "$CURRENT" >/dev/null 2>"$TEST_HOME/start.err"; then
    fail "start failed: $(tail -5 "$TEST_HOME/start.err")"
    continue
  fi
  ok "initialised"

  read -r initial max < <(grade)
  if [[ $initial -ge 0 && $initial -lt $max ]]; then ok "unsolved: $initial/$max"; else fail "unsolved state scored $initial/$max"; fi

  for t in "$DIR"/tests/partial-*.sh "$DIR"/tests/wrong-*.sh; do
    [[ -f "$t" ]] || continue
    name=$(basename "$t")
    if ! run_aux "$DIR" "$t"; then fail "$name did not apply"; p reset >/dev/null 2>&1; continue; fi
    read -r s m < <(grade)
    case "$name" in
      partial-*) if [[ $s -gt 0 && $s -lt $m ]]; then ok "$name: $s/$m"; else fail "$name scored $s/$m (expected partial)"; fi ;;
      wrong-*) if [[ $s -ge 0 && $s -lt $m ]]; then ok "$name: $s/$m"; else fail "$name scored $s/$m (expected < max)"; fi ;;
    esac
    p reset >/dev/null 2>&1 || fail "reset after $name failed"
  done

  if run_aux "$DIR" solution.sh; then
    read -r s1 m < <(grade)
    read -r s2 _ < <(grade)
    if [[ $s1 -eq $m ]]; then ok "solution: $s1/$m"; else fail "solution scored $s1/$m"; fi
    if [[ $s1 -eq $s2 ]]; then ok "repeat grading is stable"; else fail "repeat grading changed $s1 -> $s2"; fi
  else
    fail "solution.sh did not apply"
  fi

  left=$(leftover_grader_pods)
  if [[ -z "$left" ]]; then ok "no grader pods left"; else fail "grader pods left: $left"; fi

  if p reset >/dev/null 2>&1; then
    read -r s _ < <(grade)
    if [[ $s -eq $initial ]]; then ok "reset restores initial state ($s/$max)"; else fail "after reset scored $s, initially $initial"; fi
  else
    fail "reset failed"
  fi

  p finish --discard >/dev/null 2>&1 || fail "finish --discard failed"
done

echo
if [[ ${#FAILURES[@]} -eq 0 ]]; then
  echo "All exercise tests passed (${#IDS[@]} exercises)."
else
  echo "${#FAILURES[@]} failure(s):"
  printf '  %s\n' "${FAILURES[@]}"
  exit 1
fi
