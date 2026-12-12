---
title: Configure Probes
category: observability-maintenance
difficulty: medium
estimated_minutes: 7
tags: [probe, deployment]
---
# Probe の設定

Namespace `practice-ckad-003` に、Deployment `api` (2 レプリカ) がすでに存在します。

Deployment `api` のコンテナ `nginx` に、以下の Probe を追加してください。

- Readiness Probe
  - HTTP GET でパス `/`、ポート 80 を確認する
  - 5 秒間隔で実行する
- Liveness Probe
  - ポート 80 への TCP 接続を確認する
  - コンテナ起動から 10 秒経過してから開始する

変更後、ロールアウトが完了し、2 つのレプリカがすべて Ready になっていること。

制約: レプリカ数とイメージは変更しないでください。
