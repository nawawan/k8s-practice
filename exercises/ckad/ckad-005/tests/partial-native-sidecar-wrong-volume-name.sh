#!/usr/bin/env bash
# Native sidecar is fine, but the volume is not named "logs".
set -euo pipefail
cat <<'YAML' | kubectl apply -n "$PRACTICE_NAMESPACE" -f -
apiVersion: v1
kind: Pod
metadata:
  name: log-pod
spec:
  volumes:
    - name: data
      emptyDir: {}
  initContainers:
    - name: reader
      image: busybox:1.36
      restartPolicy: Always
      command: ["sh", "-c", "tail -F /var/log/app/app.log"]
      volumeMounts:
        - name: data
          mountPath: /var/log/app
  containers:
    - name: writer
      image: busybox:1.36
      command: ["sh", "-c", "while true; do date >> /var/log/app/app.log; sleep 2; done"]
      volumeMounts:
        - name: data
          mountPath: /var/log/app
YAML
