# 解答: Troubleshoot a Deployment

## 調査の流れ

```bash
NS=practice-ckad-010
kubectl -n $NS get pods                       # Pod の状態を確認
kubectl -n $NS describe pod <pod>             # Events を確認
kubectl -n $NS get deploy orders -o yaml
kubectl -n $NS get events --sort-by=.lastTimestamp
```

障害は3つあり、1つ直すと次が見えてくる構造です。

1. **Pending**
   - `describe` の Events に `Insufficient memory` が出ます。
   - requests のメモリ (64Gi) がノードの容量を超えているため、スケジュールできません。
2. **ImagePullBackOff / ErrImagePull**
   - イメージのタグが間違っています (`1.27-alpne`)。
3. **Running だが Ready にならない**
   - Readiness Probe のポート (8080) が、nginx の待ち受けポート (80) と違います。
   - Events に `Readiness probe failed: ... connection refused` が出ます。

## 修正

```bash
kubectl -n $NS patch deployment orders --type=json -p '[
  {"op": "replace", "path": "/spec/template/spec/containers/0/image", "value": "nginx:1.27-alpine"},
  {"op": "replace", "path": "/spec/template/spec/containers/0/resources/requests/memory", "value": "64Mi"},
  {"op": "replace", "path": "/spec/template/spec/containers/0/readinessProbe/httpGet/port", "value": 80}
]'
kubectl -n $NS rollout status deployment/orders
```

`kubectl edit deployment orders` でまとめて直してもかまいません。メモリ要求は、ノードに収まる値であれば正解です。

## ポイント

- Pod のステータスごとの典型的な原因:
  - **Pending**: スケジューリングの問題 (リソース不足、nodeSelector や taint)
  - **ImagePullBackOff**: イメージ名、タグ、認証の問題
  - **Running だが 0/1**: Probe の問題
  - **CrashLoopBackOff**: アプリケーションの起動失敗
- `kubectl describe` の Events には、Pod が作成から稼働に至るまでのどこで止まったかが記録されます。

## よくある誤答

- Readiness Probe や requests を削除して Ready にする (問題の制約違反)。
- Pod を削除するだけで済ませる (Deployment が同じ設定で作り直す)。

## 参考

- https://kubernetes.io/docs/tasks/debug/debug-application/debug-pods/
- https://kubernetes.io/docs/concepts/configuration/manage-resources-containers/
