---
title: SecurityContext and ServiceAccount
category: environment-configuration-security
difficulty: medium
estimated_minutes: 8
tags: [securitycontext, serviceaccount, capabilities]
---
# SecurityContext と ServiceAccount

Namespace `practice-ckad-009` で、以下の作業をしてください。

1. ServiceAccount `app-sa` を作成する。
2. 次の要件を満たす Pod `secure-app` を作成する。
   - イメージ `busybox:1.36`、コマンド `sleep 3600`
   - ServiceAccount `app-sa` で実行する
   - ServiceAccount のトークンを Pod にマウントしない
   - ユーザー ID `1000`、グループ ID `3000` でプロセスを実行する
   - コンテナのルートファイルシステムを読み取り専用にする
   - 特権昇格 (privilege escalation) を禁止する
   - すべての Linux capability を削除する
