use crate::api::QiitaApi;
use crate::article::ArticleRepo;
use crate::config::Config;
use crate::errors::QiitaError;
use crate::server;
use crate::slide::SlideRepo;
use crate::sync::{sync_articles_from_qiita, sync_slides_from_qiita};

pub async fn run(config: &Config) -> Result<(), QiitaError> {
    let api = QiitaApi::from_config(config)?;
    let user_config = config.get_user_config()?;
    let article_repo = ArticleRepo::build(&config.items_root_dir)?;
    let slide_repo = SlideRepo::build(&config.items_root_dir);

    sync_articles_from_qiita(&article_repo, &api, &user_config, false).await?;
    let slide_feature_available = sync_slides_from_qiita(&slide_repo, &api, false).await?;

    server::start_server(
        api,
        article_repo,
        slide_repo,
        user_config,
        slide_feature_available,
    )
    .await
}
