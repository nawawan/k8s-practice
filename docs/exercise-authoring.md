# 問題作成ガイド (Exercise Package Interface)

この文書は、演習基盤 (`practice` CLI) と問題パッケージの間のインターフェース仕様です。
問題を追加するときに、Rust コードの変更や CLI の再ビルドは必要ありません。

## 1. パッケージ構成

問題パッケージは 1 つのディレクトリです。

| ファイル | 必須 | 内容 |
|---|---|---|
| `question.md` | ✔ | 問題文。先頭に YAML Front Matter を置ける (任意) |
| `verify.sh` | ✔ | 採点処理のエントリーポイント |
| `setup.yaml` | | 開始時に問題の Namespace へ適用するマニフェスト |
| `setup.sh` | | 追加の初期化処理 |
| `solution.md` | | 模範解答と解説 (`practice solution` で表示) |
| その他 | | 自由。補助スクリプト、テスト用ファイル等 |

- **問題 ID** = ディレクトリ名です。
  - 英小文字・数字・`-` だけを使い、先頭と末尾は英数字にします。最大 54 文字です。
  - Namespace は `practice-<ID>` になります。
- 問題ルート (`--exercises-dir`) 以下を再帰的に走査します。`question.md` か `verify.sh` を含むディレクトリがパッケージになります。
  - どちらか片方しかない場合はエラーです。
  - パッケージの中のサブディレクトリは走査しません。
  - `.` で始まるディレクトリは無視します。
- ID が重複したり、パッケージが不正だったりした場合、`list` / `start` は明示的なエラーで終了します。

### Front Matter (任意)

```markdown
---
title: Create a Deployment
category: application-deployment
difficulty: easy          # easy | medium | hard (自由文字列。list の絞り込みに使用)
estimated_minutes: 5
tags: [deployment]
---
# 問題文 ...
```

すべて任意です。未知のキーは無視されます。Front Matter がない場合、タイトルには ID が表示されます。

## 2. ランタイム契約

`setup.sh` と `verify.sh` は `bash <script>` として実行されます。作業ディレクトリは問題ディレクトリです。
次の環境変数が渡されます。

| 変数 | 内容 |
|---|---|
| `KUBECONFIG` | 演習専用 kubeconfig の絶対パス。デフォルト Namespace は問題の Namespace |
| `PRACTICE_NAMESPACE` | 問題の Namespace (`practice-<ID>`) |
| `PRACTICE_EXERCISE_ID` | 問題 ID |
| `PRACTICE_EXERCISE_DIR` | 問題ディレクトリの絶対パス |
| `PRACTICE_STATE_DIR` | このセッション専用の書き込み可能ディレクトリ。`setup.sh` から `verify.sh` へ情報を渡すのに使う。start / reset のたびに空になる |
| `PRACTICE_GRADING_LIB` | 任意利用の採点ヘルパー (`grading.sh`) の絶対パス |

スクリプトは、CLI の内部ファイル構成 (`.practice/` の中身など) に依存してはいけません。

## 3. 初期化 (start / reset)

1. Namespace `practice-<ID>` を作成する。
   - ラベル `app.kubernetes.io/managed-by=k8s-practice` と `practice.k8s.io/exercise=<ID>` を付ける。
   - kubeconfig のデフォルト Namespace をこの Namespace にする。
2. `setup.yaml` があれば `kubectl apply -n <ns>` で適用する (タイムアウト 120 秒)。
3. `setup.sh` があれば実行する (タイムアウト 300 秒)。終了コードが 0 なら成功。
4. 成功したら、演習時間の計測を開始する。

失敗 (マニフェスト適用の失敗、0 以外の終了コード、タイムアウト) した場合は、Namespace を削除し、演習を開始しません。
`setup.sh` の出力は、失敗したときだけ表示されます (問題のネタバレを防ぐため)。

`setup.yaml` / `setup.sh` がどちらもなければ、空の Namespace だけで開始します。
Ready になるまで待つ必要がある場合は、`setup.sh` で `kubectl rollout status` 等を使って待機してください。

## 4. 採点 (verify)

`verify.sh` は、採点結果の JSON を **標準出力** に 1 つ出力し、終了コード 0 で終了します。
標準エラー出力はログ用です。`practice verify -v` で表示されます。

```json
{
  "checks": [
    {"name": "Deployment exists", "status": "pass", "points": 2, "max_points": 2},
    {"name": "Replica count",     "status": "fail", "points": 0, "max_points": 3, "message": "任意の補足"}
  ]
}
```

CLI は結果を次のように検証します。

| 条件 | 扱い |
|---|---|
| `status` が `pass` / `fail` / `error` のいずれか | 必須 |
| `points` / `max_points` が 0 以上の整数で、`max_points` ≥ 1、`points` ≤ `max_points` | 必須 |
| `pass` なら `points == max_points`、`fail` なら `points < max_points` (部分点可)、`error` なら `points == 0` | 必須 |
| `checks` が空でない | 必須 |
| 0 以外の終了コード、不正な JSON、上記の違反、タイムアウト (300 秒) | **採点エラー** (`GRADING ERROR`)。解答の誤りとは区別する |
| `error` を含む結果 | 表示はするが、確定した成績としては保存しない (`finish` が拒否する) |

配点は問題パッケージ側が決めます。CLI は合計するだけです。
誤答でも、採点処理自体が正常に終われば、終了コードは 0 にしてください。

### 採点の原則

- 最終的なリソースの状態と挙動を評価します。操作の手順や YAML の書き方には依存させません。
- 同じ結果になる別解 (例: `env` と `envFrom`、名前付きポート) は許容します。
- 問題文に書かれた要件だけを採点します。
- Kubernetes の状態は非同期に変わります。固定時間の sleep ではなく、上限付きのポーリング (`eventually`) を使います。
- 採点のために作るリソースは一意な名前にし、終了時に削除します。演習者のリソースは変更しません。
- 「拒否されること」を確認するときは、接続先が正常に動いていることを先に確かめます。DNS 障害や接続先の停止を「拒否」と誤認しないためです。

## 5. 採点ヘルパー (任意)

`source "$PRACTICE_GRADING_LIB"` で使えます。必須ではありません。プレーンな bash でも、Python 等でも構いません (例: `tests/fixtures/exercises/fx-env/verify.sh`)。

| 関数 | 説明 |
|---|---|
| `check <points> <name> <cmd...>` | `cmd` の終了コードが 0 なら pass、3 なら error、それ以外は fail |
| `finish_checks` | 結果の JSON を出力する (最後に 1 回呼ぶ) |
| `k <args...>` | 問題の Namespace に対する kubectl |
| `eventually <sec> <cmd...>` | 成功するまで 2 秒間隔でリトライする |
| `consistently <sec> <cmd...>` | 指定した期間、成功し続けること |
| `jp <kind> <name> <jsonpath>` | フィールドを取得する |
| `assert_eq <actual> <expected>` | 値を比較する |
| `assert_jsonpath <kind> <name> <jsonpath> <expected>` | フィールドの値を比較する |
| `assert_jq <kind> <name> <jq-filter>` | jq の式が true になること |
| `grader_pod [labels] [ns]` | 採点用の busybox Pod を起動し、Ready まで待って名前を出力する (失敗時は 3)。終了時に自動削除される |
| `http_ok` / `http_blocked` / `http_body <pod> <url>` | Pod 内からの HTTP 疎通を確認する |
| `log <msg>` | 標準エラー出力にログを出す |

ヘルパーは EXIT trap で採点用 Pod を削除します。`verify.sh` で独自の EXIT trap を使う場合は、その中から `_cleanup_grader_pods` を呼んでください。
bash 3.2 (macOS 標準) で動くように書かれています。

## 6. テスト用ファイル (このリポジトリの規約)

`tests/exercises/run.sh` は、次のファイルがあれば使います。CLI は関知しません。

| ファイル | 期待される結果 |
|---|---|
| `solution.sh` | 模範解答を適用する。満点になること |
| `tests/partial-*.sh` | 0 < 得点 < 満点 |
| `tests/wrong-*.sh` | 得点 < 満点 |

これらのスクリプトには、`KUBECONFIG` / `PRACTICE_NAMESPACE` / `PRACTICE_EXERCISE_ID` / `PRACTICE_EXERCISE_DIR` が渡されます。
各ケースの後には `practice reset` が実行されます。

## 7. 問題を追加する手順

1. 問題ディレクトリ (例: `exercises/ckad/ckad-011/`) を作り、`question.md` と `verify.sh` を置きます。
2. `practice list` に表示されることを確認します。
3. `practice start ckad-011` → `practice verify` で、未解答の状態が満点にならないことを確認します。
4. `solution.sh` と `tests/*.sh` を用意して、`make test-exercises IDS=ckad-011` を実行します。

リポジトリ外のディレクトリでも、`practice --exercises-dir <dir>` (または `PRACTICE_EXERCISES_DIR`) で同じように使えます。

## 8. セキュリティ上の注意

問題パッケージのスクリプトは、ホスト上でユーザー権限のまま実行されます。サンドボックスはありません。
**信頼できる問題パッケージだけを使ってください。**

CLI 自身が行う Kubernetes 操作は専用 kubeconfig に限定され、操作前に接続先も検証します。ただし、問題パッケージ内のコードがホストや他のクラスタにアクセスすることまでは防げません。
