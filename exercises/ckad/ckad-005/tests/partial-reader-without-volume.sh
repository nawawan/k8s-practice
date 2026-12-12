#!/usr/bin/env bash
# The reader does not mount the shared volume, so it sees nothing.
set -euo pipefail
cat <<'YAML' | kubectl apply -n "$PRACTICE_NAMESPACE" -f -
apiVersion: v1
kind: Pod
metadata:
  name: log-pod
spec:
  volumes:
    - name: logs
      emptyDir: {}
  containers:
    - name: writer
      image: busybox:1.36
      command: ["sh", "-c", "while true; do date >> /var/log/app/app.log; sleep 2; done"]
      volumeMounts:
        - name: logs
          mountPath: /var/log/app
    - name: reader
      image: busybox:1.36
      command: ["sh", "-c", "tail -F /var/log/app/app.log"]
YAML
