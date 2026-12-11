use std::io::{self, Write};

use crate::api::QiitaApi;
use crate::config::{Config, Credential};
use crate::errors::QiitaError;

pub async fn run(config: &Config) -> Result<(), QiitaError> {
    let domain = Config::qiita_domain();
    println!("以下のURLからQiitaのアクセストークンを発行してください:");
    println!(
        "  https://{domain}/settings/tokens/new?read_qiita=1&write_qiita=1&description=qiita-cli"
    );
    println!();

    print!("発行したトークンを入力: ");
    io::stdout().flush()?;

    let mut token = String::new();
    io::stdin().read_line(&mut token)?;
    let token = token.trim().to_string();

    let api = QiitaApi::new(&token, None, config.verbose)?;
    let user = api.authenticated_user().await?;

    config.set_credential(Credential {
        name: "qiita".to_string(),
        access_token: token,
    })?;

    println!("Hi {}!", user.id);
    println!();
    println!("次のコマンドが利用可能です:");
    println!("  qiita preview   コンテンツをブラウザでプレビュー");
    println!("  qiita new       新しい記事を追加");
    println!("  qiita pull      記事、スライドファイルをQiitaと同期");
    println!("  qiita publish   記事、スライドを投稿、更新");

    Ok(())
}
