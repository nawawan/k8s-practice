---
title: Create a Deployment
category: application-deployment
difficulty: easy
estimated_minutes: 5
tags: [deployment, resources]
---
# Deployment の作成

Namespace `practice-ckad-001` に、以下の要件を満たす Deployment を作成してください。

| 項目 | 値 |
|---|---|
| 名前 | `web` |
| レプリカ数 | 3 |
| Pod のラベル | `app=web` |
| コンテナ名 | `nginx` |
| イメージ | `nginx:1.27-alpine` |
| コンテナポート | 80 |
| リソース要求 (requests) | CPU `100m`、メモリ `64Mi` |

すべてのレプリカが Ready の状態になっていること。
