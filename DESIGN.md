# Design (as built) — Phase 1

この文書は、2つの設計文書に基づく実装をまとめたものです。

- Design Doc「Kubernetes Hands-on Practice」
- Design Amendment「Rust CLI and Decoupled Exercise Architecture」

両者が矛盾する点は、Amendment を優先しています。
問題パッケージのインターフェース仕様は [docs/exercise-authoring.md](docs/exercise-authoring.md) を参照してください。

## 1. 基本方針

**演習基盤と問題定義の疎結合**を最優先にしています。

CLI の責務は次に限定しています。

- 問題の発見と表示
- Namespace の作成・削除
- 初期化処理と採点処理の実行
- 採点結果の集計
- セッションと履歴の管理

CLI は、Kubernetes のリソース種別・正解条件・採点ロジックを一切持ちません。
問題固有の処理は、すべて問題パッケージ (`question.md`, `verify.sh`, 任意の `setup.*` 等) の中にあります。

CLI と問題パッケージの間でやり取りするのは、次の4つだけです。

- ファイル規約
- 環境変数
- 終了コード
- 採点結果の JSON

## 2. 技術スタック

| 項目 | 採用 |
|---|---|
| CLI | Rust (stable)。依存クレート: `clap`, `serde`, `serde_json`, `serde_yaml_ng` (Front Matter), `chrono`, `anyhow`, `wait-timeout` |
| 外部コマンド | `kind`, `kubectl`, `docker`, `curl` を子プロセスとして呼ぶ。kube-rs と非同期ランタイムは使わない |
| クラスタ | kind v0.33 + `kindest/node:v1.36.4` (digest 固定)。control-plane 1 + worker 1 |
| CNI | Calico v3.33.1 (マニフェストの sha256 を固定して検証)。kind のデフォルト CNI は無効化 |
| 問題のスクリプト | bash 3.2 互換 + kubectl + jq (CLI は言語を制限しない) |
| タスクランナー | Make |

## 3. モジュール構成

```text
src/main.rs      コマンドの実装、Ctx (パス解決)
src/cli.rs       clap による引数定義
src/cluster.rs   kind クラスタのライフサイクル、kubeconfig の検証 (guard)、Kube (kubectl ラッパー)
src/exercise.rs  問題パッケージの発見・読み込み・ID 検証・Front Matter
src/runner.rs    Namespace の作成・削除 (ガード付き)、setup.yaml / setup.sh の実行、スクリプトの環境変数
src/grader.rs    verify.sh の実行、JSON の検証、集計、表示
src/session.rs   session.json、結果ファイル (原子的な書き込み)、履歴
src/process.rs   外部プロセスの実行 (プロセスグループ単位のタイムアウトと kill)
```

trait、プラグイン機構、DI は導入していません。

## 4. 実行時データ

`$PRACTICE_HOME` に置きます。デフォルトはリポジトリ直下の `.practice/` です。

```text
kubeconfig          演習専用 kubeconfig (0600)。current-context の namespace = 現在の問題
kind.yaml           kind に渡した設定 (バイナリ埋め込みのものを書き出す)
cache/              Calico マニフェスト
session.json        現在のセッション
results/<id>-<UTC時刻>.json   試行ごとの結果。上書きしない
state/<id>/         PRACTICE_STATE_DIR
lib/grading.sh      PRACTICE_GRADING_LIB (バイナリ埋め込みのものを書き出す)
```

問題ディレクトリは、次の優先順位で決まります。

1. `--exercises-dir`
2. `PRACTICE_EXERCISES_DIR`
3. `<リポジトリ>/exercises`

`<リポジトリ>` はビルド時のパスです。問題を追加・変更しても、再ビルドは不要です。

## 5. 安全性

- kind には `--kubeconfig` を渡し、`~/.kube/config` を変更させません。CLI が呼ぶ kubectl にも、毎回 `--kubeconfig` を明示します。
- クラスタを操作する前に、kubeconfig を検証します。
  - current-context が `kind-k8s-practice` であること
  - server のホストが `127.0.0.1` / `localhost` であること
  - kubeconfig が存在しない場合は中断します。
- Namespace を削除する前に、次の両方を確認します。
  - 名前が `practice-<有効なID>` であること
  - ラベル `app.kubernetes.io/managed-by=k8s-practice` が付いていること
- 問題パッケージのスクリプトは「信頼されたコード」として扱い、サンドボックスはありません (README に明記)。

## 6. 採点結果の状態

| 状態 | 意味 | 保存 |
|---|---|---|
| 全チェックが `pass` / `fail` | 正常な採点 | `finish` で保存 |
| `error` を含む | 採点処理の一部に問題 | 保存しない |
| `verify.sh` の異常 (非 0 終了、不正な JSON・配点、タイムアウト) | GRADING ERROR | 保存しない |

`practice verify` の終了コードは、正常に採点できれば誤答でも 0、それ以外は 3 です。

## 7. Design Doc からの逸脱と理由

| 項目 | 元の Design Doc | 実装 | 理由 |
|---|---|---|---|
| メタデータ | `metadata.yaml` | `question.md` の Front Matter (任意) | Amendment §3 |
| CLI | `bin/practice` + `scripts/*.sh` | Rust CLI | Amendment §2 |
| 採点ヘルパー | `scripts/grading.sh` (`check` 関数) | `lib/grading.sh` をバイナリに埋め込み、`$PRACTICE_GRADING_LIB` で提供。利用は任意 | 外部の問題パッケージが、リポジトリ内の相対パスに依存しないようにするため (Amendment §5, §8) |
| 問題 ID | `metadata.yaml` の `id` | ディレクトリ名 (`ckad-001` 形式) | Amendment §3 |
| `metadata.yaml` の `namespace` / `points` | 必須 | なし。Namespace は `practice-<ID>`、配点は `verify.sh` が返す | Amendment §5, §7 |
| テスト補助 | `solution.yaml` | 任意の `solution.sh` と `tests/partial-*.sh` / `tests/wrong-*.sh` | トラブルシューティング問題は、マニフェストだけでは模範解答・誤答を自動適用できないため |
| `finish --discard` | なし | 採点せずにセッションを終了する | 採点エラーのある問題で `finish` が保存を拒否したとき、終了する手段が必要なため |
| `practice env` | なし (環境変数を案内するとだけ記載) | `export KUBECONFIG=...` を出力する | §7.2「専用 kubeconfig を利用するための環境変数設定を案内する」の具体化 |
| `verify --json` / `-v` | なし | 機械可読な出力 / verify.sh のログ表示 | 回帰テストと問題作成時のデバッグに必要なため |
| Namespace と kubeconfig | — | start / reset 時に、kubeconfig のデフォルト Namespace を問題の Namespace にする。finish で `default` に戻す | Amendment §5 |

## 8. 対象外 (Phase 2 以降)

Helm / Kustomize / Ingress の問題、カテゴリ別の成績、模擬試験モード、クラスタスコープのリソースを扱う問題は対象外です。
