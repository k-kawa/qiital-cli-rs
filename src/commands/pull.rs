use crate::api::QiitaApi;
use crate::article::ArticleRepo;
use crate::config::Config;
use crate::errors::QiitaError;
use crate::slide::SlideRepo;
use crate::sync::{sync_articles_from_qiita, sync_slides_from_qiita};

pub async fn run(config: &Config, args: &[String]) -> Result<(), QiitaError> {
    let force_update = args.iter().any(|a| a == "--force" || a == "-f");

    let api = QiitaApi::from_config(config)?;
    let user_config = config.get_user_config()?;
    let article_repo = ArticleRepo::build(&config.items_root_dir)?;
    let slide_repo = SlideRepo::build(&config.items_root_dir);

    sync_articles_from_qiita(&article_repo, &api, &user_config, force_update).await?;
    println!("Sync local articles from Qiita");

    let slide_available = sync_slides_from_qiita(&slide_repo, &api, force_update).await?;
    if slide_available {
        println!("Sync local slides from Qiita");
    }

    println!("Successful!");
    Ok(())
}
