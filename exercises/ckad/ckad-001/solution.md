# 解答: Create a Deployment

## 手順

雛形を `kubectl create` で生成し、足りない項目を追記して適用します。

```bash
export KUBECONFIG=...   # practice env の出力
kubectl -n practice-ckad-001 create deployment web \
  --image=nginx:1.27-alpine --replicas=3 --port=80 \
  --dry-run=client -o yaml > web.yaml
# web.yaml の containers[0] に resources.requests を追記してから:
kubectl -n practice-ckad-001 apply -f web.yaml
kubectl -n practice-ckad-001 rollout status deployment/web
```

`kubectl create deployment` は `app=<名前>` ラベルを自動で付与し、コンテナ名をイメージ名 (`nginx`) から決定します。

`kubectl set resources deployment web --requests=cpu=100m,memory=64Mi` で後から設定してもかまいません。

## マニフェスト

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: web
spec:
  replicas: 3
  selector:
    matchLabels:
      app: web
  template:
    metadata:
      labels:
        app: web
    spec:
      containers:
        - name: nginx
          image: nginx:1.27-alpine
          ports:
            - containerPort: 80
          resources:
            requests:
              cpu: 100m
              memory: 64Mi
```

## ポイント

- `spec.selector.matchLabels` と `spec.template.metadata.labels` は一致している必要があります。
- `requests` はスケジューリング時に確保されるリソース量です。上限の `limits` とは別物です。

## よくある誤答

- `--replicas` を指定し忘れて 1 レプリカのまま。
- `requests` ではなく `limits` に値を設定している。

## 参考

- https://kubernetes.io/docs/concepts/workloads/controllers/deployment/
- https://kubernetes.io/docs/concepts/configuration/manage-resources-containers/
