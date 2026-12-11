use chrono::{DateTime, Utc};
use chrono_tz::Asia::Tokyo;

use crate::api::QiitaApi;
use crate::config::Config;
use crate::errors::{BOLD, QiitaError, RESET};

fn format_jst(iso: &str) -> String {
    match DateTime::parse_from_rfc3339(iso) {
        Ok(dt) => dt
            .with_timezone(&Tokyo)
            .format("%Y/%m/%d %H:%M")
            .to_string(),
        Err(_) => iso.to_string(),
    }
}

pub async fn run(config: &Config) -> Result<(), QiitaError> {
    let api = QiitaApi::from_config(config)?;
    let campaigns = api.posting_campaigns(1, 100).await?;

    let now = Utc::now();
    let ongoing: Vec<_> = campaigns
        .into_iter()
        .filter(|c| {
            DateTime::parse_from_rfc3339(&c.start_at)
                .map(|start| start.with_timezone(&Utc) <= now)
                .unwrap_or(false)
        })
        .collect();

    if ongoing.is_empty() {
        println!("開催中の記事投稿キャンペーンはありません");
        return Ok(());
    }

    for (idx, c) in ongoing.iter().enumerate() {
        if idx > 0 {
            println!();
        }
        println!("{BOLD}{}{RESET}", c.title);
        println!("  UUID: {}", c.uuid);
        println!(
            "  期間: {} 〜 {}",
            format_jst(&c.start_at),
            format_jst(&c.end_at)
        );
        println!("  キャンペーンページ: {}", c.link_url);
        println!("  規約: {}", c.term_url);
    }

    Ok(())
}
