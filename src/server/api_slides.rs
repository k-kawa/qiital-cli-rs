use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::SlidePreviewPage;
use crate::server::AppState;
use crate::slide::{QiitaSlide, check_slide_frontmatter_type, validate_slide};

#[derive(Debug, Serialize)]
pub struct SlideViewModel {
    pub id: Option<String>,
    pub name: String,
    pub title: String,
    pub updated_at: Option<String>,
    pub slides_show_path: String,
    pub published: bool,
    pub modified: bool,
}

impl From<&QiitaSlide> for SlideViewModel {
    fn from(s: &QiitaSlide) -> Self {
        Self {
            id: s.id.clone(),
            name: s.name.clone(),
            title: s.title.clone(),
            updated_at: s.updated_at.clone(),
            slides_show_path: s.slides_show_path.clone(),
            published: s.published,
            modified: s.modified,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct SlidesListResponse {
    pub draft: Vec<SlideViewModel>,
    pub published: Vec<SlideViewModel>,
}

#[derive(Debug, Serialize)]
pub struct SlidesShowViewModel {
    pub title: String,
    pub pages: Vec<SlidePreviewPage>,
    pub css: String,
    pub error_messages: Vec<String>,
    pub slides_show_path: String,
    pub slide_path: String,
    pub published: bool,
    pub modified: bool,
    pub is_older_than_remote: bool,
    pub theme: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ShowQuery {
    pub basename: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PublishBody {
    pub basename: Option<String>,
}

fn not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(json!({ "message": "Not found" })),
    )
        .into_response()
}

pub async fn list_slides(State(state): State<Arc<AppState>>) -> Response {
    if !state.slide_feature_available {
        return not_found();
    }

    match state.slide_repo.load_slides() {
        Ok(slides) => {
            let mut draft = Vec::new();
            let mut published = Vec::new();
            for s in &slides {
                let vm = SlideViewModel::from(s);
                if s.published {
                    published.push(vm);
                } else {
                    draft.push(vm);
                }
            }
            Json(SlidesListResponse { draft, published }).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "message": e.to_string() })),
        )
            .into_response(),
    }
}

pub async fn create_slide(State(state): State<Arc<AppState>>) -> Response {
    if !state.slide_feature_available {
        return not_found();
    }

    match state.slide_repo.create_new_slide(None) {
        Ok(Some(basename)) => Json(json!({ "basename": basename })).into_response(),
        Ok(None) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "message": "Failed to create slide" })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "message": e.to_string() })),
        )
            .into_response(),
    }
}

pub async fn show_slide(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<ShowQuery>,
) -> Response {
    if !state.slide_feature_available {
        return not_found();
    }

    let slide_res = if id == "show" {
        match query.basename.as_deref() {
            Some(b) => state.slide_repo.load_slide_by_basename(b),
            None => Ok(None),
        }
    } else {
        state.slide_repo.load_slide_by_id(&id)
    };

    let slide = match slide_res {
        Ok(Some(s)) => s,
        Ok(None) => return not_found(),
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "message": e.to_string() })),
            )
                .into_response();
        }
    };

    let type_errors = check_slide_frontmatter_type(&slide.raw_frontmatter);
    if !type_errors.is_empty() {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "errorMessages": type_errors })),
        )
            .into_response();
    }

    let markdown = match slide.to_markdown() {
        Ok(md) => md,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "message": e.to_string() })),
            )
                .into_response();
        }
    };

    let preview = match state.api.preview_slide(&markdown).await {
        Ok(p) => p,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "message": e.to_string() })),
            )
                .into_response();
        }
    };

    let error_messages = validate_slide(&slide);

    Json(SlidesShowViewModel {
        title: slide.title,
        pages: preview.pages,
        css: preview.css,
        error_messages,
        slides_show_path: slide.slides_show_path,
        slide_path: slide.slide_path,
        published: slide.published,
        modified: slide.modified,
        is_older_than_remote: slide.is_older_than_remote,
        theme: slide.theme,
    })
    .into_response()
}

pub async fn publish_slide(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<PublishBody>,
) -> Response {
    if !state.slide_feature_available {
        return not_found();
    }

    let slide_res = if id == "post" {
        match body.basename.as_deref() {
            Some(b) if !b.is_empty() => state.slide_repo.load_slide_by_basename(b),
            _ => Ok(None),
        }
    } else {
        state.slide_repo.load_slide_by_id(&id)
    };

    let slide = match slide_res {
        Ok(Some(s)) => s,
        Ok(None) => return not_found(),
        Err(_) => return Json(json!({ "success": false })).into_response(),
    };

    let req = match slide.to_post_request() {
        Ok(r) => r,
        Err(_) => return Json(json!({ "success": false })).into_response(),
    };

    let result = if let Some(ref existing_id) = slide.id {
        match state.api.patch_slide(existing_id, &req).await {
            Ok(resp) => state.slide_repo.save_slide(&resp, true).map(|_| resp.uuid),
            Err(e) => Err(e),
        }
    } else {
        match state.api.post_slide(&req).await {
            Ok(resp) => state
                .slide_repo
                .update_slide_frontmatter(&slide.name, &resp.uuid, &resp.updated_at)
                .and_then(|_| state.slide_repo.save_slide(&resp, true))
                .map(|_| resp.uuid),
            Err(e) => Err(e),
        }
    };

    match result {
        Ok(uuid) => Json(json!({ "success": true, "uuid": uuid })).into_response(),
        Err(_) => Json(json!({ "success": false })).into_response(),
    }
}
