---
title: ConfigMap and Secret
category: environment-configuration-security
difficulty: medium
estimated_minutes: 7
tags: [configmap, secret, env, volume]
---
# ConfigMap と Secret

Namespace `practice-ckad-002` で、以下の作業をしてください。

1. 次のデータを持つ ConfigMap `app-config` を作成する。
   - `APP_MODE=production`
   - `APP_PORT=8080`
2. 次のデータを持つ Secret `app-secret` (type `Opaque`) を作成する。
   - `DB_PASSWORD=s3cr3t-pass`
3. 次の Pod `app` を作成する。
   - イメージ `busybox:1.36`、コマンド `sleep 3600`
   - 環境変数 `APP_MODE` の値を ConfigMap `app-config` から取得する
   - 環境変数 `DB_PASSWORD` の値を Secret `app-secret` から取得する
   - ConfigMap `app-config` を `/etc/app` にマウントし、各キーがファイルとして参照できる

制約: 環境変数の値を Pod のマニフェストに直接書いてはいけません。
