# 解答: Configure Probes

## 手順

```bash
kubectl -n practice-ckad-003 edit deployment api
# または manifest を取得して編集し apply
kubectl -n practice-ckad-003 rollout status deployment/api
```

コンテナ `nginx` に以下を追加します。

```yaml
          readinessProbe:
            httpGet:
              path: /
              port: 80
            periodSeconds: 5
          livenessProbe:
            tcpSocket:
              port: 80
            initialDelaySeconds: 10
```

`port` には名前付きポート (`http`) も指定できます。

## ポイント

- **Readiness Probe**: 失敗している間、Pod は Service のエンドポイントから外れます。コンテナは再起動されません。
- **Liveness Probe**: 失敗が `failureThreshold` 回続くと、kubelet がコンテナを再起動します。
- **Startup Probe**: 起動に時間がかかるアプリで、起動が完了するまで Liveness / Readiness Probe を止めます。
- Pod テンプレートを変更すると新しい ReplicaSet が作られ、ローリングアップデートが行われます。

## よくある誤答

- Readiness Probe のポートを間違えて、Pod がいつまでも Ready にならない (ロールアウトが止まる)。
- `initialDelaySeconds` と `periodSeconds` を取り違える。

## 参考

- https://kubernetes.io/docs/tasks/configure-pod-container/configure-liveness-readiness-startup-probes/
