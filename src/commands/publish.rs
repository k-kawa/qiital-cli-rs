use futures_util::future::try_join_all;

use crate::api::QiitaApi;
use crate::article::{ArticleRepo, QiitaItem, validate_publish_item};
use crate::config::Config;
use crate::errors::{QiitaError, RED, RESET};
use crate::slide::{QiitaSlide, SlideRepo, validate_publish_slide};
use crate::sync::{sync_articles_from_qiita, sync_slides_from_qiita};

enum PublishTarget {
    Article(QiitaItem),
    Slide(QiitaSlide),
}

pub async fn run(config: &Config, args: &[String]) -> Result<i32, QiitaError> {
    let mut all = false;
    let mut force = false;
    let mut basenames: Vec<String> = Vec::new();

    for arg in args {
        match arg.as_str() {
            "--all" => all = true,
            "--force" | "-f" => force = true,
            _ => basenames.push(arg.clone()),
        }
    }

    let api = QiitaApi::from_config(config)?;
    let user_config = config.get_user_config()?;
    let article_repo = ArticleRepo::build(&config.items_root_dir)?;
    let slide_repo = SlideRepo::build(&config.items_root_dir);

    // Always sync from Qiita first so .remote mirrors are up to date
    sync_articles_from_qiita(&article_repo, &api, &user_config, false).await?;
    let slide_available = sync_slides_from_qiita(&slide_repo, &api, false).await?;

    let mut targets: Vec<PublishTarget> = Vec::new();

    if all {
        let items = article_repo.load_items()?;
        for item in items {
            if !item.ignore_publish && (item.modified || item.id.is_none()) {
                targets.push(PublishTarget::Article(item));
            }
        }

        let slides = slide_repo.load_slides()?;
        let candidate_slides: Vec<QiitaSlide> = slides
            .into_iter()
            .filter(|s| !s.ignore_publish && (s.modified || s.id.is_none()))
            .collect();
        if slide_available {
            for slide in candidate_slides {
                targets.push(PublishTarget::Slide(slide));
            }
        } else if !candidate_slides.is_empty() {
            println!(
                "Skip publishing slides: the slide feature is only available to Qiita beta users"
            );
        }
    } else {
        for basename in &basenames {
            if let Some(item) = article_repo.load_item_by_basename(basename)? {
                targets.push(PublishTarget::Article(item));
            } else if let Some(slide) = slide_repo.load_slide_by_basename(basename)? {
                if !slide_available {
                    eprintln!(
                        "Error: '{basename}' is a slide, but the slide feature is only available to Qiita beta users"
                    );
                    return Ok(1);
                }
                targets.push(PublishTarget::Slide(slide));
            } else {
                eprintln!("Error: '{basename}' is not found");
                return Ok(1);
            }
        }
    }

    // Validate all targets before publishing anything
    let mut has_validation_error = false;
    for target in &targets {
        match target {
            PublishTarget::Article(item) => {
                let errs = validate_publish_item(item, force);
                for err in errs {
                    eprintln!("{RED}{}: {err}{RESET}", item.name);
                    has_validation_error = true;
                }
            }
            PublishTarget::Slide(slide) => {
                let errs = validate_publish_slide(slide, force);
                for err in errs {
                    eprintln!("{RED}{}: {err}{RESET}", slide.name);
                    has_validation_error = true;
                }
            }
        }
    }

    if has_validation_error {
        return Ok(1);
    }

    if targets.is_empty() {
        println!("Nothing to publish");
        return Ok(0);
    }

    let publish_futures = targets.into_iter().map(|target| {
        let api = api.clone();
        let article_repo = article_repo.clone();
        let slide_repo = slide_repo.clone();
        async move {
            match target {
                PublishTarget::Article(item) => {
                    let req = item.to_post_request();
                    if let Some(ref existing_id) = item.id {
                        let resp = api.patch_item(existing_id, &req).await?;
                        article_repo.save_item(&resp, true)?;
                        println!("Updated: {} -> {}", item.name, resp.id);
                    } else {
                        let resp = api.post_item(&req).await?;
                        article_repo.update_item_uuid(&item.name, &resp.id)?;
                        article_repo.save_item(&resp, true)?;
                        println!("Posted: {} -> {}", item.name, resp.id);
                    }
                }
                PublishTarget::Slide(slide) => {
                    let req = slide.to_post_request()?;
                    if let Some(ref existing_id) = slide.id {
                        let resp = api.patch_slide(existing_id, &req).await?;
                        slide_repo.save_slide(&resp, true)?;
                        println!("Updated (slide): {} -> {}", slide.name, resp.uuid);
                    } else {
                        let resp = api.post_slide(&req).await?;
                        slide_repo.update_slide_frontmatter(
                            &slide.name,
                            &resp.uuid,
                            &resp.updated_at,
                        )?;
                        slide_repo.save_slide(&resp, true)?;
                        println!("Posted (slide): {} -> {}", slide.name, resp.uuid);
                    }
                }
            }
            Ok::<(), QiitaError>(())
        }
    });

    try_join_all(publish_futures).await.map_err(|e| match e {
        QiitaError::Forbidden(msg) => QiitaError::ForbiddenOrBadRequest(msg),
        other => other,
    })?;

    println!("Successful!");
    Ok(0)
}
