# 解答: Roll Back a Failed Rolling Update

## 調査

```bash
NS=practice-ckad-007
kubectl -n $NS rollout status deployment/frontend     # 終わらない
kubectl -n $NS get pods                                # ImagePullBackOff の Pod がある
kubectl -n $NS rollout history deployment/frontend
kubectl -n $NS rollout history deployment/frontend --revision=1   # 以前のイメージを確認
```

## 修正

```bash
kubectl -n $NS rollout undo deployment/frontend        # 直前のリビジョンに戻す
kubectl -n $NS rollout status deployment/frontend

kubectl -n $NS patch deployment frontend \
  -p '{"spec":{"strategy":{"rollingUpdate":{"maxSurge":1,"maxUnavailable":0}}}}'
```

`kubectl set image` で元のイメージを指定し直しても正解です。

## ポイント

- `maxUnavailable` は、更新中に Ready でなくてもよい Pod の最大数です。0 にすると、利用可能な Pod 数がレプリカ数を下回りません。
- `maxSurge` は、更新中にレプリカ数を超えて作成してよい Pod の最大数です。
- 両方は 0 にできません (更新が進まなくなるため)。
- パーセントで指定した場合、`maxSurge` は切り上げ、`maxUnavailable` は切り捨てで計算されます。
- `rollout undo --to-revision=N` で、特定のリビジョンに戻せます。

## よくある誤答

- 問題のある Pod を削除するだけで済ませる (Deployment が同じ壊れたイメージで作り直す)。
- `maxSurge` と `maxUnavailable` を取り違える。

## 参考

- https://kubernetes.io/docs/concepts/workloads/controllers/deployment/#rolling-back-a-deployment
- https://kubernetes.io/docs/concepts/workloads/controllers/deployment/#rolling-update-deployment
