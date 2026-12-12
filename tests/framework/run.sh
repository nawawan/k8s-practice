#!/usr/bin/env bash
# Integration tests of the practice CLI against the kind cluster, using the
# fixture packages in tests/fixtures (an exercise directory outside exercises/).
#
#   tests/framework/run.sh
#
# Uses a separate PRACTICE_HOME so the user's session and history are untouched.
set -uo pipefail

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
PRACTICE=${PRACTICE:-$ROOT/target/debug/practice}
FIX=$ROOT/tests/fixtures
KUBECONFIG_SRC=${PRACTICE_KUBECONFIG:-$ROOT/.practice/kubeconfig}
[[ -f "$KUBECONFIG_SRC" ]] || { echo "kubeconfig not found; run 'practice cluster create'" >&2; exit 1; }

TEST_HOME=$(mktemp -d "${TMPDIR:-/tmp}/practice-fw.XXXXXX")
NEW_EX=$(mktemp -d "${TMPDIR:-/tmp}/practice-newex.XXXXXX")
trap 'rm -rf "$TEST_HOME" "$NEW_EX"' EXIT
cp "$KUBECONFIG_SRC" "$TEST_HOME/kubeconfig"
export PRACTICE_HOME=$TEST_HOME
export KUBECONFIG=$TEST_HOME/kubeconfig

USER_KUBECONFIG="$HOME/.kube/config"
hash_user_kubeconfig() { [[ -f "$USER_KUBECONFIG" ]] && shasum -a 256 "$USER_KUBECONFIG" | cut -d' ' -f1 || echo none; }
USER_KUBECONFIG_BEFORE=$(hash_user_kubeconfig)

p() { "$PRACTICE" --exercises-dir "$FIX/exercises" "$@"; }

PASSED=0
FAILURES=()
t() { # <description> <command...>: command must succeed
  local d=$1; shift
  if "$@" >"$TEST_HOME/out" 2>&1; then PASSED=$((PASSED + 1)); echo "  ok   $d"
  else FAILURES+=("$d"); echo "  FAIL $d"; sed 's/^/       | /' "$TEST_HOME/out" | tail -15; fi
}
expect() { # <code> <needle> <command...>: exit code is <code> and output contains <needle>
  local want=$1 needle=$2 out rc; shift 2
  out=$("$@" 2>&1); rc=$?
  echo "$out"
  [[ $rc -eq $want ]] || { echo "exit code $rc, expected $want"; return 1; }
  [[ "$out" == *"$needle"* ]] || { echo "output does not contain '$needle'"; return 1; }
}
contains() { # <needle> <command...>: output contains needle (exit code ignored)
  local needle=$1 out; shift
  out=$("$@" 2>&1); echo "$out"
  [[ "$out" == *"$needle"* ]]
}
ns_exists() { kubectl get namespace "$1" >/dev/null 2>&1; }
no_session() { contains "No active exercise" p status; }
results_count() { ls "$TEST_HOME/results"/*.json 2>/dev/null | wc -l | tr -d ' '; }
verify_json() { p verify --json 2>/dev/null; }
score_is() { local out; out=$(verify_json); echo "$out"; [[ "$(jq -r '"\(.score)/\(.max_score)"' <<<"$out")" == "$1" ]]; }

echo "== discovery"
t "list finds all fixture packages" contains fx-setup-fails p list
t "package without metadata is listed" bash -c "'$PRACTICE' --exercises-dir '$FIX/exercises' list | grep -E '^fx-minimal +- +- +fx-minimal$'"
t "metadata is shown" contains "Runtime contract fixture" p list
t "difficulty filter" bash -c "out=\$('$PRACTICE' --exercises-dir '$FIX/exercises' list --difficulty easy | tail -n +2); [[ \$out == fx-env* && \$(wc -l <<<\"\$out\") -eq 1 ]]"
t "duplicate IDs are an error" expect 1 "duplicate exercise ID 'fx-dup'" "$PRACTICE" --exercises-dir "$FIX/invalid-duplicate" list
t "incomplete package is an error" expect 1 "missing verify.sh" "$PRACTICE" --exercises-dir "$FIX/invalid-incomplete" list
t "unknown ID is rejected" expect 1 "not found" p start fx-nope
t "malformed ID is rejected" expect 1 "must be lowercase" p start "../etc"
t "PRACTICE_EXERCISES_DIR is honoured" bash -c "PRACTICE_EXERCISES_DIR='$FIX/exercises' '$PRACTICE' list | grep -q fx-minimal"

echo "== minimal package: question.md + verify.sh only"
t "start" p start fx-minimal
t "namespace created with management label" bash -c "kubectl get ns practice-fx-minimal -o jsonpath='{.metadata.labels.app\.kubernetes\.io/managed-by}' | grep -qx k8s-practice"
t "second start is refused" expect 1 "in progress" p start fx-env
t "status shows the session" contains "practice-fx-minimal" p status
t "show without ID shows the current question" contains "Minimal exercise" p show
t "verify passes" score_is 1/1
t "finish saves a result" contains "Result saved" p finish
t "result file has the expected shape" bash -c "jq -e '.exercise_id == \"fx-minimal\" and .score == 1 and .max_score == 1 and (.elapsed_seconds >= 0) and (.checks | length == 1)' '$TEST_HOME'/results/fx-minimal-*.json"
t "namespace deleted after finish" bash -c "! kubectl get ns practice-fx-minimal"
t "kubeconfig namespace reset" bash -c "[[ \$(kubectl config view --minify -o 'jsonpath={..namespace}') == default ]]"
t "session cleared" no_session
t "history lists the attempt" contains "fx-minimal" p history

echo "== runtime contract, setup and reset"
t "start with setup.yaml and setup.sh" p start fx-env
t "all contract checks pass" score_is 8/8
t "breaking the state lowers the score" bash -c "kubectl -n practice-fx-env delete configmap from-setup-yaml >/dev/null && out=\$('$PRACTICE' --exercises-dir '$FIX/exercises' verify --json); jq -e '.score == 7' <<<\"\$out\""
t "reset" contains "was reset" p reset
t "reset restores the initial state" score_is 8/8
t "finish --discard saves nothing" bash -c "before=\$(ls '$TEST_HOME/results' | wc -l); '$PRACTICE' finish --discard && [[ \$(ls '$TEST_HOME/results' | wc -l) -eq \$before ]]"
t "namespace deleted after discard" bash -c "! kubectl get ns practice-fx-env"

echo "== partial scores (helper library)"
t "start" p start fx-partial
t "partial score is aggregated" score_is 2/5
t "verify exits 0 for a wrong answer" expect 0 "Score: 2/5" p verify
t "finish saves the partial result" bash -c "'$PRACTICE' --exercises-dir '$FIX/exercises' finish >/dev/null && jq -e '.score == 2 and .max_score == 5' '$TEST_HOME'/results/fx-partial-*.json"

for fx in fx-bad-json fx-nonzero-exit fx-bad-points; do
  echo "== broken grader: $fx"
  before=$(results_count)
  t "start" p start "$fx"
  t "verify reports a grading error (exit 3)" expect 3 "GRADING ERROR" p verify
  t "verify --json reports grading_error" bash -c "'$PRACTICE' verify --json | jq -e '.grading_error | length > 0'"
  t "finish refuses to save (exit 3)" expect 3 "NOT saved" p finish
  t "no result saved, session kept" bash -c "[[ \$(ls '$TEST_HOME'/results/*.json 2>/dev/null | wc -l | tr -d ' ') == $before ]] && '$PRACTICE' status | grep -q $fx"
  t "finish --discard ends the session" p finish --discard
done

echo "== error check is not a final result"
before=$(results_count)
t "start" p start fx-error-check
t "verify shows ERROR and exits 3" expect 3 "[ERROR]" p verify
t "verify --json has_error" bash -c "'$PRACTICE' verify --json | jq -e '.has_error == true and .score == 1 and .max_score == 3'"
t "finish refuses to save" expect 3 "NOT saved" p finish
t "no result saved" bash -c "[[ \$(ls '$TEST_HOME'/results/*.json 2>/dev/null | wc -l | tr -d ' ') == $before ]]"
t "discard" p finish --discard

echo "== failing setup"
t "start fails" expect 1 "setup is failing on purpose" p start fx-setup-fails
t "no session was created" no_session
t "namespace was cleaned up" bash -c "! kubectl get ns practice-fx-setup-fails"

echo "== new package added at runtime (no rebuild)"
mkdir -p "$NEW_EX/brand-new"
cat >"$NEW_EX/brand-new/question.md" <<'EOF'
Create a ConfigMap named hello.
EOF
cat >"$NEW_EX/brand-new/verify.sh" <<'EOF'
#!/usr/bin/env bash
if kubectl get configmap hello >/dev/null 2>&1; then s=pass p=4; else s=fail p=0; fi
echo "{\"checks\":[{\"name\":\"ConfigMap hello exists\",\"status\":\"$s\",\"points\":$p,\"max_points\":4}]}"
EOF
pn() { "$PRACTICE" --exercises-dir "$NEW_EX" "$@"; }
t "new package is discovered" contains brand-new pn list
t "start" pn start brand-new
t "unsolved is not full marks" bash -c "'$PRACTICE' verify --json | jq -e '.score == 0'"
t "solve with plain kubectl (namespace from kubeconfig)" kubectl create configmap hello
t "solved gets full marks" bash -c "'$PRACTICE' verify --json | jq -e '.score == 4 and .max_score == 4'"
t "finish" pn finish

echo "== safety guards"
t "refuses to delete a namespace outside the naming rule" bash -c "
  echo '{\"exercise_id\":\"fx-minimal\",\"namespace\":\"kube-system\",\"exercise_dir\":\"$FIX/exercises/fx-minimal\",\"started_at\":\"2026-01-01T00:00:00Z\",\"status\":\"active\"}' >'$TEST_HOME/session.json'
  ! '$PRACTICE' finish --discard && kubectl get ns kube-system >/dev/null"
kubectl create namespace practice-unlabeled >/dev/null 2>&1
t "refuses to delete a practice-* namespace without the management label" bash -c "
  echo '{\"exercise_id\":\"unlabeled\",\"namespace\":\"practice-unlabeled\",\"exercise_dir\":\"$FIX/exercises/fx-minimal\",\"started_at\":\"2026-01-01T00:00:00Z\",\"status\":\"active\"}' >'$TEST_HOME/session.json'
  '$PRACTICE' finish --discard 2>&1 | grep -q 'lacks the label' && kubectl get ns practice-unlabeled >/dev/null"
kubectl delete namespace practice-unlabeled --wait=false >/dev/null 2>&1
rm -f "$TEST_HOME/session.json"
OTHER=$(mktemp -d "${TMPDIR:-/tmp}/practice-other.XXXXXX")
cp "$TEST_HOME/kubeconfig" "$OTHER/kubeconfig"
KUBECONFIG="$OTHER/kubeconfig" kubectl config rename-context kind-k8s-practice prod-cluster >/dev/null
t "refuses a kubeconfig whose context is not the practice cluster" bash -c "
  PRACTICE_HOME='$OTHER' '$PRACTICE' --exercises-dir '$FIX/exercises' start fx-minimal 2>&1 | grep -q 'refusing to operate'"
t "...and creates nothing" bash -c "! kubectl get ns practice-fx-minimal"
rm -rf "$OTHER"
t "missing kubeconfig is an error" bash -c "
  PRACTICE_HOME='$TEST_HOME/nowhere' '$PRACTICE' --exercises-dir '$FIX/exercises' start fx-minimal 2>&1 | grep -q 'kubeconfig not found'"
t "user's ~/.kube/config was not modified" bash -c "[[ '$(hash_user_kubeconfig)' == '$USER_KUBECONFIG_BEFORE' ]]"

echo
if [[ ${#FAILURES[@]} -eq 0 ]]; then
  echo "All framework tests passed ($PASSED)."
else
  echo "$PASSED passed, ${#FAILURES[@]} failed:"
  printf '  %s\n' "${FAILURES[@]}"
  exit 1
fi
