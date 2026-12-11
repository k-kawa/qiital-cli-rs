use crate::config::ConfigOptions;

pub const HELP_TEXT: &str = r#"USAGE:
qiita <COMMAND> [<OPTIONS>]

COMMAND:
  init                    記事をGitHubで管理するための初期設定
  login                   Qiita APIの認証認可
  new [<basename>] ...    新しい記事を追加
  new --slide [<basename>] ...
                          新しいスライドを追加（Qiitaのベータ版を利用しているユーザーのみ）
  preview                 コンテンツをブラウザでプレビュー
  publish <basename> ...  記事、スライドを投稿、更新
  publish --all           全ての記事、スライドを投稿、更新
  pull                    記事、スライドファイルをQiitaと同期
  posting-campaigns       開催中の記事投稿キャンペーン一覧を表示（最大100件）
  version                 Qiita CLIのバージョンを表示
  help                    ヘルプを表示

OPTIONS:
  --credential <credential_dir>
    Qiita CLIの認証情報を配置するディレクトリを指定

  --root <root_dir>
    記事ファイルをダウンロードするディレクトリを指定

  --verbose
    詳細表示オプションを有効

  --config
    設定ファイルを配置するディレクトリを指定

詳細についてはReadme(https://github.com/increments/qiita-cli)をご覧ください"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedCli {
    pub command: String,
    pub command_args: Vec<String>,
    pub config_options: ConfigOptions,
}

/// Permissive argument parser matching Node's `arg(..., { permissive: true })` in `src/main.ts`.
pub fn parse_cli_args<I, S>(args: I) -> Result<ParsedCli, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let raw: Vec<String> = args.into_iter().map(Into::into).collect();
    let mut config_options = ConfigOptions::default();
    let mut positional: Vec<String> = Vec::new();

    let mut i = 0;
    while i < raw.len() {
        let arg = &raw[i];
        if arg == "--" {
            positional.extend(raw[i + 1..].iter().cloned());
            break;
        }
        if let Some(val) = arg.strip_prefix("--credential=") {
            config_options.credential_dir = Some(val.to_string());
        } else if arg == "--credential" {
            i += 1;
            let val = raw
                .get(i)
                .ok_or_else(|| "option requires argument: --credential".to_string())?;
            config_options.credential_dir = Some(val.clone());
        } else if let Some(val) = arg.strip_prefix("--profile=") {
            config_options.profile = Some(val.to_string());
        } else if arg == "--profile" {
            i += 1;
            let val = raw
                .get(i)
                .ok_or_else(|| "option requires argument: --profile".to_string())?;
            config_options.profile = Some(val.clone());
        } else if let Some(val) = arg.strip_prefix("--config=") {
            config_options.user_config_dir = Some(val.to_string());
        } else if arg == "--config" {
            i += 1;
            let val = raw
                .get(i)
                .ok_or_else(|| "option requires argument: --config".to_string())?;
            config_options.user_config_dir = Some(val.clone());
        } else if let Some(val) = arg.strip_prefix("--root=") {
            config_options.items_root_dir = Some(val.to_string());
        } else if arg == "--root" {
            i += 1;
            let val = raw
                .get(i)
                .ok_or_else(|| "option requires argument: --root".to_string())?;
            config_options.items_root_dir = Some(val.clone());
        } else if arg == "--verbose" {
            config_options.verbose = true;
        } else {
            positional.push(arg.clone());
        }
        i += 1;
    }

    let command = positional
        .first()
        .cloned()
        .unwrap_or_else(|| "preview".to_string());
    let command_args = if positional.len() > 1 {
        positional[1..].to_vec()
    } else {
        Vec::new()
    };

    Ok(ParsedCli {
        command,
        command_args,
        config_options,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_preview() {
        let parsed = parse_cli_args(Vec::<String>::new()).unwrap();
        assert_eq!(parsed.command, "preview");
        assert!(parsed.command_args.is_empty());
    }

    #[test]
    fn parses_global_flags_anywhere() {
        let parsed = parse_cli_args([
            "publish",
            "--all",
            "--root",
            "./articles",
            "--force",
            "--verbose",
            "--profile=work",
        ])
        .unwrap();
        assert_eq!(parsed.command, "publish");
        assert_eq!(parsed.command_args, vec!["--all", "--force"]);
        assert_eq!(
            parsed.config_options.items_root_dir.as_deref(),
            Some("./articles")
        );
        assert_eq!(parsed.config_options.profile.as_deref(), Some("work"));
        assert!(parsed.config_options.verbose);
    }

    #[test]
    fn parses_help_and_version_flags_as_command() {
        assert_eq!(parse_cli_args(["--help"]).unwrap().command, "--help");
        assert_eq!(parse_cli_args(["--version"]).unwrap().command, "--version");
    }
}
