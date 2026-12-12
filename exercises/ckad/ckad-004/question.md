---
title: Troubleshoot a Service
category: services-networking
difficulty: hard
estimated_minutes: 10
tags: [service, troubleshooting, endpoints]
---
# Service のトラブルシューティング

Namespace `practice-ckad-004` では、Deployment `shop` (2 レプリカ) が Web ページを配信しています。
クラスタ内のクライアントは Service `shop-svc` (`http://shop-svc`、ポート 80) 経由でこのページにアクセスしますが、現在はアクセスできません。

原因を調査し、Service `shop-svc` 経由で Deployment `shop` のすべての Pod にアクセスできるようにしてください。

制約:

- Deployment `shop` は変更しないでください。
- Service の名前 `shop-svc` とポート番号 80 は変更しないでください。
