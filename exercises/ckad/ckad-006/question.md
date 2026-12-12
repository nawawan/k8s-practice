---
title: Restrict Ingress with a NetworkPolicy
category: services-networking
difficulty: hard
estimated_minutes: 10
tags: [networkpolicy]
---
# NetworkPolicy による通信制御

Namespace `practice-ckad-006` には、次のワークロードが存在します。

| リソース | ラベル | 説明 |
|---|---|---|
| Deployment / Service `db` | `app=db` | ポート 80 で待ち受けるデータベース (の代わり) |
| Deployment / Service `cache` | `app=cache` | ポート 80 で待ち受けるキャッシュ |
| Pod `api` | `role=api` | アプリケーション |
| Pod `web` | `role=web` | フロントエンド |

NetworkPolicy `db-policy` を作成し、以下を満たしてください。

- `app=db` の Pod への受信 (Ingress) 通信は、同じ Namespace の `role=api` ラベルを持つ Pod からの TCP 80 番ポートだけを許可する
- それ以外の送信元からの `app=db` の Pod への通信は、すべて拒否する
- `app=db` 以外の Pod (`cache` など) への通信には影響を与えない

制約: 既存の Deployment、Service、Pod は変更しないでください。
