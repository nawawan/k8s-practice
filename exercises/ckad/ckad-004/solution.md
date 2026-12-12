# 解答: Troubleshoot a Service

## 調査の流れ

```bash
NS=practice-ckad-004
kubectl -n $NS get svc shop-svc -o wide         # selector と port / targetPort を確認
kubectl -n $NS get endpointslices -l kubernetes.io/service-name=shop-svc
kubectl -n $NS get pods --show-labels            # Pod の実際のラベル
kubectl -n $NS get deploy shop -o yaml | grep -A3 ports   # コンテナの listen ポート
kubectl -n $NS run tmp --rm -it --image=busybox:1.36 --restart=Never -- wget -qO- http://shop-svc
```

## 原因

障害は2つ重なっています。

1. Service の `selector` が Pod のラベルと一致していません。そのためエンドポイントが空です。
2. `targetPort` がコンテナの listen ポート (80) と違います。エンドポイントがあっても接続できません。

## 修正

```bash
kubectl -n $NS patch service shop-svc --type=json -p '[
  {"op": "replace", "path": "/spec/selector", "value": {"app": "shop", "tier": "frontend"}},
  {"op": "replace", "path": "/spec/ports/0/targetPort", "value": 80}
]'
```

`kubectl edit svc shop-svc` で直接直してもかまいません。`targetPort: http` (名前付きポート) も正解です。

## ポイント

- Service が応答しないときは、まずエンドポイント (EndpointSlice) が空かどうかを確認します。空ならセレクタの問題です。エンドポイントはあるのに接続できないなら、ポートの問題です。
- `selector` はすべてのキーと値が一致した Pod だけを選択します (AND 条件)。

## よくある誤答

- selector だけ直して targetPort を見落とす。
- Deployment 側のラベルを変更して合わせる (問題の制約違反)。

## 参考

- https://kubernetes.io/docs/concepts/services-networking/service/
- https://kubernetes.io/docs/tasks/debug/debug-application/debug-service/
