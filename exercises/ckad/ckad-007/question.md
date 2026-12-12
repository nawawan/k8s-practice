---
title: Roll Back a Failed Rolling Update
category: application-deployment
difficulty: medium
estimated_minutes: 7
tags: [deployment, rolling-update, rollback]
---
# ローリングアップデートとロールバック

Namespace `practice-ckad-007` の Deployment `frontend` (4 レプリカ) でイメージを更新したところ、ロールアウトが完了しなくなりました。

1. Deployment `frontend` を、更新前に正常に動作していたイメージに戻し、4 つのレプリカがすべて利用可能 (Available) な状態にしてください。
2. 今後のローリングアップデートで、次の 2 点が守られるように更新戦略を設定してください。
   - 利用可能な Pod の数が、レプリカ数 (4) を下回らない
   - 更新中に追加で作成される Pod は、同時に最大 1 つまで

制約: レプリカ数は変更しないでください。
