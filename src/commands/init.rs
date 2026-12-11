use std::env;
use std::fs;
use std::path::Path;

use crate::config::Config;
use crate::errors::QiitaError;

const PUBLISH_WORKFLOW_YML: &str = r#"# Please set 'QIITA_TOKEN' secret to your repository
name: Publish articles

on:
  push:
    branches:
      - main
      - master
  workflow_dispatch:

permissions:
  contents: write

concurrency:
  group: ${{ github.workflow }}-${{ github.ref }}
  cancel-in-progress: false

jobs:
  publish_articles:
    runs-on: ubuntu-latest
    timeout-minutes: 5
    steps:
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0
      - uses: increments/qiita-cli/actions/publish@v1
        with:
          qiita-token: ${{ secrets.QIITA_TOKEN }}
          root: "."
"#;

const GITIGNORE_CONTENT: &str = ".remote\nnode_modules\n";

fn create_file_if_absent(path: &Path, content: &str) -> Result<(), QiitaError> {
    println!("Creating {}", path.display());
    if path.exists() {
        println!("Already exists.");
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, content)?;
    println!("Created!");
    Ok(())
}

pub fn run(config: &Config) -> Result<(), QiitaError> {
    let cwd = env::current_dir()?;

    let workflow_path = cwd.join(".github").join("workflows").join("publish.yml");
    create_file_if_absent(&workflow_path, PUBLISH_WORKFLOW_YML)?;

    let gitignore_path = cwd.join(".gitignore");
    create_file_if_absent(&gitignore_path, GITIGNORE_CONTENT)?;

    let user_config = config.get_user_config()?;
    let user_config_json = serde_json::to_string_pretty(&user_config)?;
    create_file_if_absent(&config.user_config_path(), &user_config_json)?;

    println!();
    println!("初期設定が完了しました。次のコマンドを実行して記事の作成を始めましょう！");
    println!("  qiita login");
    println!("  qiita preview");

    Ok(())
}
