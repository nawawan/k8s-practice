---
title: Sidecar with a Shared Volume
category: application-design-build
difficulty: medium
estimated_minutes: 7
tags: [pod, sidecar, multi-container, emptydir]
---
# サイドカーと共有ボリューム

Namespace `practice-ckad-005` に、以下の要件を満たす Pod `log-pod` を作成してください。

- `emptyDir` ボリューム `logs` を持つ
- コンテナ `writer`
  - イメージ `busybox:1.36`
  - コマンド: `sh -c 'while true; do date >> /var/log/app/app.log; sleep 2; done'`
  - ボリューム `logs` を `/var/log/app` にマウントする
- サイドカーコンテナ `reader`
  - イメージ `busybox:1.36`
  - コマンド: `sh -c 'tail -F /var/log/app/app.log'`
  - ボリューム `logs` を `/var/log/app` にマウントする

`kubectl logs log-pod -c reader` で、`writer` が書き込んだログを確認できること。
