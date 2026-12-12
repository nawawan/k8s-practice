#!/usr/bin/env bash
# Deliberately does not use the helper library: plain bash + kubectl + jq.
res() { # <name> <ok?>
  if [[ $2 == 0 ]]; then s=pass; p=1; else s=fail; p=0; fi
  jq -cn --arg n "$1" --arg s "$s" --argjson p "$p" '{name:$n,status:$s,points:$p,max_points:1}'
}
{
  [[ "$PRACTICE_EXERCISE_ID" == fx-env ]]; res "exercise id" $?
  [[ "$PRACTICE_NAMESPACE" == practice-fx-env ]]; res "namespace" $?
  [[ "$PWD" == "$PRACTICE_EXERCISE_DIR" && -f "$PRACTICE_EXERCISE_DIR/verify.sh" ]]; res "working directory" $?
  [[ "$KUBECONFIG" == /* && -f "$KUBECONFIG" ]]; res "absolute kubeconfig" $?
  [[ -f "$PRACTICE_STATE_DIR/setup-marker" ]]; res "state dir shared with setup" $?
  [[ "$(kubectl config view --minify -o 'jsonpath={..namespace}')" == "$PRACTICE_NAMESPACE" ]]; res "kubeconfig namespace" $?
  kubectl get configmap from-setup-yaml >/dev/null 2>&1; res "configmap from setup.yaml" $?
  [[ -f "$PRACTICE_GRADING_LIB" ]]; res "grading lib available" $?
} | jq -cs '{checks: .}'
