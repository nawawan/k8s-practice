#!/usr/bin/env bash
# shellcheck source=/dev/null
source "$PRACTICE_GRADING_LIB"

C='.spec.template.spec.containers[] | select(.name == "nginx")'

available() {
  k get deployment frontend >/dev/null 2>&1 || return 1
  eventually 90 assert_jq deployment frontend '
    .spec.replicas == 4 and .status.observedGeneration == .metadata.generation
    and .status.updatedReplicas == 4 and .status.availableReplicas == 4
    and .status.replicas == 4 and (.status.unavailableReplicas // 0) == 0'
}

# Resolve an int-or-percent value against 4 replicas (surge rounds up, unavailable rounds down).
INTSTR='def resolve(v; up): if v == null then null
  elif (v|type) == "number" then v
  elif (v|test("%$")) then ((v|rtrimstr("%")|tonumber) * 4 / 100) | (if up then ceil else floor end)
  else (v|tonumber) end;'

check 3 "Image is the last working one" assert_jq deployment frontend "[$C | .image] == [\"nginx:1.27-alpine\"]"
check 3 "4 replicas are updated and available" available
check 2 "Available Pods never drop below the replica count" \
  assert_jq deployment frontend "$INTSTR .spec.strategy.type == \"RollingUpdate\" and resolve(.spec.strategy.rollingUpdate.maxUnavailable; false) == 0"
check 2 "At most 1 extra Pod during updates" \
  assert_jq deployment frontend "$INTSTR resolve(.spec.strategy.rollingUpdate.maxSurge; true) == 1"

finish_checks
