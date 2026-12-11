use crate::api::QiitaApi;
use crate::article::ArticleRepo;
use crate::config::UserConfig;
use crate::errors::QiitaError;
use crate::slide::SlideRepo;

/// Fetches all authenticated user's articles (up to 100 pages x 100 items) and saves to repo.
pub async fn sync_articles_from_qiita(
    repo: &ArticleRepo,
    api: &QiitaApi,
    user_config: &UserConfig,
    force_update: bool,
) -> Result<(), QiitaError> {
    let mut items = Vec::new();
    for page in 1..=100 {
        let fetched = api.authenticated_user_items(page, 100).await?;
        if fetched.is_empty() {
            break;
        }
        items.extend(fetched);
    }

    for item in items {
        if item.private && !user_config.include_private {
            continue;
        }
        repo.save_item(&item, force_update)?;
    }

    Ok(())
}

/// Fetches all authenticated user's slides. Returns `Ok(false)` when beta feature is unavailable.
pub async fn sync_slides_from_qiita(
    repo: &SlideRepo,
    api: &QiitaApi,
    force_update: bool,
) -> Result<bool, QiitaError> {
    let mut slides = Vec::new();
    for page in 1..=100 {
        match api.authenticated_user_slides(page, 100).await {
            Ok(fetched) => {
                if fetched.is_empty() {
                    break;
                }
                slides.extend(fetched);
            }
            Err(QiitaError::BetaFeatureRequired(_)) => {
                return Ok(false);
            }
            Err(e) => return Err(e),
        }
    }

    for slide in slides {
        repo.save_slide(&slide, force_update)?;
    }

    Ok(true)
}
