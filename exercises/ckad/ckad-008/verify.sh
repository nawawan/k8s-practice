#!/usr/bin/env bash
# shellcheck source=/dev/null
source "$PRACTICE_GRADING_LIB"

every_5_minutes() {
  local s
  s=$(jp cronjob report '{.spec.schedule}') || return 1
  s=$(echo "$s" | tr -s ' ' | sed 's/^ //; s/ $//')
  case "$s" in
    "*/5 * * * *" | "0/5 * * * *" | "0-59/5 * * * *" | "0,5,10,15,20,25,30,35,40,45,50,55 * * * *") return 0 ;;
  esac
  log "schedule is '$s'"
  return 1
}

job_complete() {
  k get job report-manual >/dev/null 2>&1 || return 1
  eventually 60 assert_jq job report-manual '(.status.succeeded // 0) >= 1'
}

job_output() {
  k get job report-manual >/dev/null 2>&1 || return 1
  _out() {
    local out
    out=$(k logs job/report-manual 2>/dev/null)
    [[ "$out" == *report-generated* ]] || { log "job log: '$out'"; return 1; }
  }
  eventually 30 _out
}

C='.spec.jobTemplate.spec.template.spec.containers[] | select(.name == "report")'

check 2 "CronJob report runs every 5 minutes" every_5_minutes
check 1 "Container report uses busybox:1.36" assert_jq cronjob report "[$C | .image] == [\"busybox:1.36\"]"
check 2 "Concurrent runs are forbidden" assert_jsonpath cronjob report '{.spec.concurrencyPolicy}' Forbid
check 1 "Keeps 2 successful and 1 failed job" \
  assert_jq cronjob report '.spec.successfulJobsHistoryLimit == 2 and .spec.failedJobsHistoryLimit == 1'
check 2 "Job report-manual completed" job_complete
check 2 "Job report-manual printed report-generated" job_output

finish_checks
