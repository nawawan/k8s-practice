---
title: Troubleshoot a Deployment
category: observability-maintenance
difficulty: hard
estimated_minutes: 12
tags: [deployment, troubleshooting, pending, imagepullbackoff, probe]
---
# Deployment のトラブルシューティング

Namespace `practice-ckad-010` の Deployment `orders` (3 レプリカ) の Pod が正常に稼働していません。
このアプリケーションは nginx (1.27 系、alpine 版) で、ポート 80 で HTTP リクエストを受け付けます。

原因を調査して修正し、次の状態にしてください。

- 3 つのレプリカがすべて Ready になっている
- Service `orders` 経由で HTTP リクエストに応答する

制約:

- レプリカ数、Pod のラベル、Service `orders` は変更しないでください。
- Readiness Probe は削除しないでください。
- コンテナのリソース要求 (requests) は削除しないでください (値の変更は可)。
