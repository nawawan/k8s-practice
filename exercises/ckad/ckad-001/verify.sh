#!/usr/bin/env bash
# shellcheck source=/dev/null
source "$PRACTICE_GRADING_LIB"

NGINX='.spec.template.spec.containers[] | select(.name == "nginx")'

all_ready() {
  k get deployment web >/dev/null 2>&1 || return 1
  eventually 60 assert_jq deployment web \
    '.spec.replicas == 3 and .status.readyReplicas == 3 and .status.updatedReplicas == 3'
}

check 1 "Deployment web exists" k get deployment web
check 2 "Replica count is 3" assert_jsonpath deployment web '{.spec.replicas}' 3
check 1 "Pod template has label app=web" assert_jsonpath deployment web '{.spec.template.metadata.labels.app}' web
check 2 "Container nginx uses image nginx:1.27-alpine" \
  assert_jq deployment web "[$NGINX | .image] == [\"nginx:1.27-alpine\"]"
check 1 "Container port 80" \
  assert_jq deployment web "[$NGINX | .ports[]?.containerPort] | any(.[]; . == 80)"
check 2 "Resource requests cpu=100m memory=64Mi" \
  assert_jq deployment web "[$NGINX | .resources.requests | (.cpu == \"100m\" and .memory == \"64Mi\")] == [true]"
check 1 "All 3 replicas are Ready" all_ready

finish_checks
