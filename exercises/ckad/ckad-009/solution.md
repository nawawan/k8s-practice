# 解答: SecurityContext and ServiceAccount

## マニフェスト

```yaml
apiVersion: v1
kind: ServiceAccount
metadata:
  name: app-sa
---
apiVersion: v1
kind: Pod
metadata:
  name: secure-app
spec:
  serviceAccountName: app-sa
  automountServiceAccountToken: false
  securityContext:          # Pod レベル: 全コンテナに適用
    runAsUser: 1000
    runAsGroup: 3000
  containers:
    - name: app
      image: busybox:1.36
      command: ["sleep", "3600"]
      securityContext:      # コンテナレベル
        readOnlyRootFilesystem: true
        allowPrivilegeEscalation: false
        capabilities:
          drop: ["ALL"]
```

## 確認

```bash
NS=practice-ckad-009
kubectl -n $NS exec secure-app -- id                 # uid=1000 gid=3000
kubectl -n $NS exec secure-app -- touch /tmp/x       # Read-only file system
kubectl -n $NS exec secure-app -- ls /var/run/secrets/kubernetes.io/serviceaccount   # 存在しない
```

## ポイント

- 次のフィールドは、コンテナレベルの `securityContext` にしか書けません。
  - `readOnlyRootFilesystem`
  - `allowPrivilegeEscalation`
  - `capabilities`
- `runAsUser` と `runAsGroup` は、Pod レベルとコンテナレベルのどちらにも書けます。両方にある場合は、コンテナレベルが優先されます。
- トークンの自動マウントは、ServiceAccount 側 (`automountServiceAccountToken: false`) でも止められます。Pod 側で指定した値が優先されます。
- Pod の `serviceAccountName` は、作成後に変更できません。

## よくある誤答

- `capabilities` や `readOnlyRootFilesystem` を Pod レベルの `securityContext` に書いてしまう (バリデーションエラー)。
- `serviceAccount` / `serviceAccountName` を指定し忘れ、`default` で動いている。

## 参考

- https://kubernetes.io/docs/tasks/configure-pod-container/security-context/
- https://kubernetes.io/docs/tasks/configure-pod-container/configure-service-account/
