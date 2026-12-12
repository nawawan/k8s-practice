# 解答: ConfigMap and Secret

## 手順

```bash
NS=practice-ckad-002
kubectl -n $NS create configmap app-config \
  --from-literal=APP_MODE=production --from-literal=APP_PORT=8080
kubectl -n $NS create secret generic app-secret --from-literal=DB_PASSWORD=s3cr3t-pass
kubectl -n $NS run app --image=busybox:1.36 --dry-run=client -o yaml \
  --command -- sleep 3600 > app.yaml
# app.yaml に env / volumeMounts / volumes を追記して apply
kubectl -n $NS apply -f app.yaml
kubectl -n $NS exec app -- printenv APP_MODE DB_PASSWORD
kubectl -n $NS exec app -- ls /etc/app
```

## マニフェスト (Pod 部分)

```yaml
apiVersion: v1
kind: Pod
metadata:
  name: app
spec:
  containers:
    - name: app
      image: busybox:1.36
      command: ["sleep", "3600"]
      env:
        - name: APP_MODE
          valueFrom:
            configMapKeyRef:
              name: app-config
              key: APP_MODE
        - name: DB_PASSWORD
          valueFrom:
            secretKeyRef:
              name: app-secret
              key: DB_PASSWORD
      volumeMounts:
        - name: config
          mountPath: /etc/app
  volumes:
    - name: config
      configMap:
        name: app-config
```

`envFrom` で ConfigMap / Secret の全キーをまとめて環境変数にしても正解です。

## ポイント

- Secret の `data` は base64 でエンコードされた値です。`stringData` を使えば平文で書け、API サーバーが変換します。
- 環境変数は Pod の起動時に一度だけ読み込まれます。ConfigMap を更新しても、Pod を再作成するまで反映されません。ボリュームマウントしたファイルは時間差で更新されます。
- Pod の env や volumes の大半は作成後に変更できません。変更するときは Pod を削除して作り直します (`kubectl replace --force -f`)。

## よくある誤答

- 値を `env[].value` に直接書いている (問題の制約違反)。
- Secret の `data` に base64 エンコードしていない平文を書いてしまう。

## 参考

- https://kubernetes.io/docs/tasks/configure-pod-container/configure-pod-configmap/
- https://kubernetes.io/docs/concepts/configuration/secret/
