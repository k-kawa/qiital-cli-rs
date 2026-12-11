use std::env;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use serde_json::json;

use crate::server::AppState;

const EMBEDDED_README: &str = include_str!("../../README.md");

pub async fn get_readme(State(state): State<Arc<AppState>>) -> Response {
    match state.api.preview(EMBEDDED_README).await {
        Ok(rendered_body) => Json(json!({ "renderedBody": rendered_body })).into_response(),
        Err(_) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "message": "Not found" })),
        )
            .into_response(),
    }
}

pub async fn redirect_asset(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Response {
    let (env_key, asset_key) = match name.as_str() {
        "article.css" => ("QIITA_ASSETS_ARTICLE_CSS", "article_css_url"),
        "embed-init.js" => ("QIITA_ASSETS_EMBED_INIT_JS", "v3_embed_init_js_url"),
        "favicon.ico" => ("QIITA_ASSETS_FAVICON", "favicon_url"),
        _ => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "message": "Not found" })),
            )
                .into_response();
        }
    };

    if let Ok(override_url) = env::var(env_key)
        && !override_url.is_empty()
    {
        return Redirect::temporary(&override_url).into_response();
    }

    match state.get_asset_urls().await {
        Ok(map) => match map.get(asset_key) {
            Some(url) => Redirect::temporary(url).into_response(),
            None => (
                StatusCode::NOT_FOUND,
                Json(json!({ "message": "Not found" })),
            )
                .into_response(),
        },
        Err(_) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "message": "Not found" })),
        )
            .into_response(),
    }
}

pub async fn redirect_emoji(Path(q): Path<String>) -> Response {
    let clean = q.trim_start_matches('/');
    Redirect::temporary(&format!("https://cdn.qiita.com/emoji/{clean}")).into_response()
}
