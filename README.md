# qiita-cli (Rust)

[`increments/qiita-cli`](https://github.com/increments/qiita-cli) (v1.13.0) と完全互換の Rust 製シングルバイナリ CLI です。Node.js ランタイム不要で、すべてのコマンドおよびローカルプレビューサーバー（Web UI・ライブリロード・Marp スライドプレビュー含む）が単一の `qiita` バイナリで動作します。

## インストール

[GitHub Releases](https://github.com/k-kawa/qiital-cli-rs/releases) から各環境向けバイナリ（Linux x86_64/ARM64、macOS x86_64/Apple Silicon、Windows x86_64）をダウンロードし、`PATH` の通ったディレクトリに配置してください。

## ビルド

```bash
cargo build --release
# バイナリ: target/release/qiita
```

## コマンド一覧

- `qiita init` — GitHub 管理用の初期設定ファイル（`.github/workflows/publish.yml`, `.gitignore`, `qiita.config.json`）を生成
- `qiita login` — Qiita API の認証トークンを登録（`~/.config/qiita-cli/credentials.json`）
- `qiita new [<basename> ...]` — 新規記事を作成（`--slide` で新規 Marp スライドを作成）
- `qiita preview` — ローカルプレビューサーバーを起動（サブコマンド省略時のデフォルト）
- `qiita publish <basename> ...` / `qiita publish --all` — 記事・スライドを Qiita に投稿・更新（`-f` / `--force` 対応）
- `qiita pull` — Qiita 上の記事・スライドをローカルに同期（`-f` / `--force` 対応）
- `qiita posting-campaigns` — 開催中の記事投稿キャンペーン一覧を表示
- `qiita version` / `qiita --version` — バージョン表示
- `qiita help` / `qiita --help` — ヘルプ表示

## グローバルオプション・環境変数

- `--credential <dir>` / `XDG_CONFIG_HOME`
- `--profile <name>` / `QIITA_TOKEN`
- `--config <dir>` / `QIITA_CLI_USER_CONFIG_DIR`
- `--root <dir>` / `QIITA_CLI_ITEMS_ROOT`
- `--verbose`
- `QIITA_DOMAIN`（デフォルト: `qiita.com`）
