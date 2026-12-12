---
title: Schedule a CronJob
category: application-design-build
difficulty: easy
estimated_minutes: 6
tags: [cronjob, job]
---
# CronJob の作成

Namespace `practice-ckad-008` で、以下の作業をしてください。

1. 次の要件を満たす CronJob `report` を作成する。
   - 5 分ごとに実行する
   - コンテナ名 `report`、イメージ `busybox:1.36`
   - コマンド `echo report-generated` を実行する
   - 前回のジョブが実行中の場合は、新しいジョブを起動しない
   - 成功したジョブの履歴を 2 件、失敗したジョブの履歴を 1 件保持する
2. スケジュールを待たずに動作を確認するため、CronJob `report` をもとに Job `report-manual` を作成し、完了させる。
