# 解答: Restrict Ingress with a NetworkPolicy

## マニフェスト

```yaml
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata:
  name: db-policy
spec:
  podSelector:
    matchLabels:
      app: db
  policyTypes:
    - Ingress
  ingress:
    - from:
        - podSelector:
            matchLabels:
              role: api
      ports:
        - protocol: TCP
          port: 80
```

## 動作確認

```bash
NS=practice-ckad-006
kubectl -n $NS exec api -- wget -qO- -T 3 http://db      # 成功する
kubectl -n $NS exec web -- wget -qO- -T 3 http://db      # タイムアウトする
kubectl -n $NS exec web -- wget -qO- -T 3 http://cache   # 成功する
```

## ポイント

- `podSelector` で選ばれた Pod は「隔離」され、ポリシーで許可された通信だけを受け付けます。どのポリシーにも選ばれていない Pod は、すべての通信を受け付けます。
- `from` の中の `podSelector` は、同じ Namespace の Pod を表します。別の Namespace の Pod を許可するには `namespaceSelector` を組み合わせます。
- `from` と `ports` は同じ `ingress` ルールの中にあると AND 条件です。
- `ingress` ルールに `from` がない場合は、全送信元を許可します。`ingress` そのものがない場合は、全拒否です。
- NetworkPolicy は、対応した CNI (この環境では Calico) を使っていなければ効きません。

## よくある誤答

- `podSelector: {}` で Namespace 内の全 Pod を対象にしてしまい、`cache` への通信まで制限される。
- `from` を書き忘れて、全送信元を許可してしまう。
- `from` の下に `- podSelector` と `- namespaceSelector` を別要素として書き、OR 条件になってしまう。

## 参考

- https://kubernetes.io/docs/concepts/services-networking/network-policies/
