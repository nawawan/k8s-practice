# k8s-practice

CKAD 相当の Kubernetes 実技問題を、ローカルの kind クラスタで繰り返し解くための演習基盤です。

- 問題ごとに独立した Namespace に初期状態を作ります。何度でもリセットして解き直せます。
- 採点は自動です。リソースの状態に加えて、実際の挙動 (HTTP 疎通、NetworkPolicy による遮断、実行 UID など) も確認します。部分点があります。
- 問題はディレクトリを追加するだけで増やせます (CLI の再ビルドは不要)。仕様は [docs/exercise-authoring.md](docs/exercise-authoring.md) を参照してください。

設計は [DESIGN.md](DESIGN.md) を参照してください。

## 必要なもの

macOS (Apple Silicon) で動作確認しています。Linux でも動く構成です。

| ツール | 確認したバージョン | インストール例 |
|---|---|---|
| Docker (Docker Desktop 等) | 28.3 | — |
| kind | v0.33.0 | `brew install kind` |
| kubectl | v1.32 以降 | `brew install kubectl` |
| Rust (cargo) | 1.92 | https://rustup.rs |
| jq | 1.7 | `brew install jq` |
| curl, bash, make | macOS 標準 | — |

Docker には、メモリを 4GB 以上割り当ててください。

固定しているバージョン:

| コンポーネント | バージョン |
|---|---|
| ノードイメージ | `kindest/node:v1.36.4` (digest 固定) |
| Calico | v3.33.1 (マニフェストの sha256 を検証) |
| 演習で使うイメージ | `nginx:1.27-alpine`, `busybox:1.36` |

## セットアップ

```bash
make install                  # practice CLI を ~/.cargo/bin にインストール (cargo install)
practice cluster create       # kind クラスタ (control-plane 1 + worker 1) と Calico を構築
eval "$(practice env)"        # このシェルの kubectl を演習クラスタに向ける
```

`cluster create` は、Node、Calico、CoreDNS が利用可能になるまで待ちます。初回は数分かかります。
クラスタが既にあれば、作り直しません。

### 既存の Kubernetes 環境への影響について

- 演習用の kubeconfig は `.practice/kubeconfig` に作られます。`~/.kube/config` は変更しません。
- CLI が実行する kubectl には、毎回この kubeconfig を明示的に指定します。
- 操作の前に、次の 2 点を検証します。
  - コンテキストが `kind-k8s-practice` であること
  - API サーバーが `127.0.0.1` であること
- Namespace を削除できるのは、次の両方を満たすものだけです。
  - 名前が `practice-` で始まる
  - 管理ラベル `app.kubernetes.io/managed-by=k8s-practice` が付いている
- `practice env` (`export KUBECONFIG=...`) は、実行したシェルの中でだけ有効です。

## 演習の流れ

```bash
practice list                         # 問題一覧
practice list --difficulty hard       # 難易度で絞り込み (--category も可)
practice start ckad-001               # 初期化して問題文を表示し、計測を開始
# ... 別のターミナルでも eval "$(practice env)" して kubectl で解答する ...
practice verify                       # 採点 (何度でも可)
practice show                         # 問題文の再表示
practice status                       # 現在の問題・Namespace・経過時間
practice reset                        # 初期状態に戻して解き直す (計測もリセット)
practice solution                     # 模範解答と解説
practice finish                       # 最終採点 → 結果を保存 → Namespace を削除
practice history                      # 過去の結果
```

- 同時に進められる演習は 1 問だけです。
- 解答の途中でやめる場合は、`practice finish --discard` を使います。採点も保存もせずに終了します。
- 採点結果の見方:
  - `PASS` / `FAIL`: 解答に対する判定です。
  - `ERROR`: 採点処理側の問題です (採点用 Pod が起動できない等)。ERROR を含む結果は確定しないので、`finish` は保存を拒否します。
  - `GRADING ERROR`: 採点スクリプト自体の異常です。
- 終了コード:
  - `practice verify`: 正常に採点できたら 0 (誤答でも 0)、採点エラーなら 3。
  - `--json` を付けると、結果を JSON で出力します。

### 別のディレクトリの問題を使う

```bash
practice --exercises-dir ~/my-exercises list
practice --exercises-dir ~/my-exercises start broken-service
# または export PRACTICE_EXERCISES_DIR=~/my-exercises
```

## 問題一覧 (Phase 1)

| ID | 難易度 | 内容 |
|---|---|---|
| ckad-001 | easy | Deployment |
| ckad-002 | medium | ConfigMap / Secret |
| ckad-003 | medium | Probe |
| ckad-004 | hard | Service のトラブルシューティング |
| ckad-005 | medium | サイドカー / emptyDir |
| ckad-006 | hard | NetworkPolicy |
| ckad-007 | medium | ローリングアップデート / ロールバック |
| ckad-008 | easy | CronJob |
| ckad-009 | medium | SecurityContext / ServiceAccount |
| ckad-010 | hard | Deployment のトラブルシューティング |

## 問題の追加

`question.md` と `verify.sh` を置いたディレクトリを `exercises/` 以下 (または任意の場所) に作るだけです。
詳細は [docs/exercise-authoring.md](docs/exercise-authoring.md) を参照してください。

> **注意:** 問題パッケージの `setup.sh` / `verify.sh` は、ホスト上でユーザー権限のまま実行されます (サンドボックスなし)。信頼できる問題パッケージだけを使ってください。

## テスト

```bash
make test-unit         # Rust のユニットテスト (クラスタ不要)
make test-framework    # CLI の結合テスト (tests/fixtures の問題を使用)
make test-exercises    # 全問題の回帰テスト (IDS="ckad-001 ckad-006" で絞り込み)
make lint              # fmt / clippy / bash -n
```

結合テストと回帰テストは、一時的な `PRACTICE_HOME` を使います。そのため、利用中のセッションや履歴には影響しません。
ただし、同じクラスタを使うので、演習中に実行すると同じ問題の Namespace と衝突します。

## クリーンアップ

```bash
practice finish --discard     # 進行中の演習があれば終了
practice cluster delete       # kind クラスタと .practice/kubeconfig を削除
rm -rf .practice              # 履歴なども含めてすべて削除する場合
cargo uninstall k8s-practice  # CLI のアンインストール
```

## ファイル配置

```text
Cargo.toml, src/           Rust CLI (cli / cluster / exercise / runner / grader / session / process)
cluster/kind.yaml          kind クラスタ定義 (バイナリに埋め込み)
lib/grading.sh             任意利用の採点ヘルパー (バイナリに埋め込み、$PRACTICE_GRADING_LIB で提供)
exercises/ckad/ckad-NNN/   問題パッケージ
tests/framework/           CLI 結合テスト
tests/fixtures/            結合テスト用の問題パッケージ
tests/exercises/run.sh     問題の回帰テスト
docs/exercise-authoring.md 問題パッケージのインターフェース仕様
.practice/                 実行時データ (Git 管理外): kubeconfig, session.json, results/, state/
```

`.practice/` の場所は、環境変数 `PRACTICE_HOME` で変更できます。
