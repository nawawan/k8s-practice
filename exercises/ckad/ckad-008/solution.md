# 解答: Schedule a CronJob

## 手順

```bash
NS=practice-ckad-008
kubectl -n $NS create cronjob report --image=busybox:1.36 --schedule="*/5 * * * *" \
  --dry-run=client -o yaml -- echo report-generated > report.yaml
# report.yaml に concurrencyPolicy / *JobsHistoryLimit を追記し、コンテナ名を report にする
kubectl -n $NS apply -f report.yaml
kubectl -n $NS create job report-manual --from=cronjob/report
kubectl -n $NS wait --for=condition=Complete job/report-manual --timeout=60s
kubectl -n $NS logs job/report-manual
```

## マニフェスト

```yaml
apiVersion: batch/v1
kind: CronJob
metadata:
  name: report
spec:
  schedule: "*/5 * * * *"
  concurrencyPolicy: Forbid
  successfulJobsHistoryLimit: 2
  failedJobsHistoryLimit: 1
  jobTemplate:
    spec:
      template:
        spec:
          restartPolicy: OnFailure
          containers:
            - name: report
              image: busybox:1.36
              command: ["echo", "report-generated"]
```

## ポイント

- `concurrencyPolicy` の値:
  - `Allow` (デフォルト): 同時実行を許可する
  - `Forbid`: 前回のジョブが実行中なら、今回の実行をスキップする
  - `Replace`: 前回のジョブを止めて、置き換える
- Job の Pod の `restartPolicy` には、`Never` か `OnFailure` しか指定できません。
- `kubectl create job --from=cronjob/<name>` で、CronJob の jobTemplate から即座に Job を作れます。

## よくある誤答

- `kubectl create cronjob` が生成するコンテナ名 (CronJob 名と同じ) を確認せずに使う。この問題では、たまたま同じ名前です。
- 履歴の上限のフィールド名を `spec.jobTemplate` の下に書いてしまう (正しくは CronJob の `spec` 直下)。

## 参考

- https://kubernetes.io/docs/concepts/workloads/controllers/cron-jobs/
