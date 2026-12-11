use std::env;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::server::AppState;

const EMBEDDED_README: &str = include_str!("../../README.md");

fn redirect_found(url: &str) -> Response {
    match HeaderValue::from_str(url) {
        Ok(loc) => (StatusCode::FOUND, [(header::LOCATION, loc)]).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "message": "Invalid redirect URL" })),
        )
            .into_response(),
    }
}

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
        return redirect_found(&override_url);
    }

    match state.get_asset_urls().await {
        Ok(map) => match map.get(asset_key) {
            Some(url) => redirect_found(url),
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
    redirect_found(&format!("https://cdn.qiita.com/emoji/{clean}"))
}
