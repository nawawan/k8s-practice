# 解答: Sidecar with a Shared Volume

## マニフェスト

```yaml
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
      volumeMounts:
        - name: logs
          mountPath: /var/log/app
```

```bash
kubectl -n practice-ckad-005 apply -f log-pod.yaml
kubectl -n practice-ckad-005 logs log-pod -c reader -f
```

## 別解: ネイティブサイドカー

Kubernetes 1.29 以降では、`restartPolicy: Always` を指定した `initContainers` をサイドカーとして使えます。
この書き方ではサイドカーがメインコンテナより先に起動し、後に終了します。この解答も正解として扱います。

```yaml
  initContainers:
    - name: reader
      image: busybox:1.36
      restartPolicy: Always
      command: ["sh", "-c", "tail -F /var/log/app/app.log"]
      volumeMounts:
        - name: logs
          mountPath: /var/log/app
```

## ポイント

- `emptyDir` は Pod が作られたときに空の状態で作られ、Pod 内のすべてのコンテナから共有できます。Pod が削除されると中身も消えます。
- 複数のコンテナがあるとき、`kubectl logs` / `exec` では `-c` でコンテナを指定します。
- `tail -F` は、ファイルがまだ存在しなくても作成されるまで待ちます。

## よくある誤答

- 片方のコンテナにだけ volumeMounts を書く。
- `hostPath` など、別種のボリュームを使う。

## 参考

- https://kubernetes.io/docs/concepts/storage/volumes/#emptydir
- https://kubernetes.io/docs/concepts/workloads/pods/sidecar-containers/
