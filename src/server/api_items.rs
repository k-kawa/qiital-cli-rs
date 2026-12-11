use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::article::{QiitaItem, check_frontmatter_type, validate_item};
use crate::config::Config;
use crate::server::AppState;

#[derive(Debug, Serialize)]
pub struct ItemViewModel {
    pub id: Option<String>,
    pub items_show_path: String,
    pub secret: bool,
    pub title: String,
    pub updated_at: String,
    pub modified: bool,
    pub parent: Vec<String>,
}

impl From<&QiitaItem> for ItemViewModel {
    fn from(item: &QiitaItem) -> Self {
        Self {
            id: item.id.clone(),
            items_show_path: item.items_show_path.clone(),
            secret: item.secret,
            title: item.title.clone(),
            updated_at: item.updated_at.clone(),
            modified: item.modified,
            parent: item.parent_segments(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ItemsListResponse {
    pub private: Vec<ItemViewModel>,
    pub draft: Vec<ItemViewModel>,
    pub public: Vec<ItemViewModel>,
}

#[derive(Debug, Serialize)]
pub struct PostingCampaignViewModel {
    pub title: String,
    pub link_url: String,
    pub agreed: bool,
}

#[derive(Debug, Serialize)]
pub struct ItemsShowViewModel {
    pub error_messages: Vec<String>,
    pub is_older_than_remote: bool,
    pub item_path: String,
    pub modified: bool,
    pub organization_url_name: Option<String>,
    pub posting_campaign: Option<PostingCampaignViewModel>,
    pub secret: bool,
    pub published: bool,
    pub qiita_item_url: Option<String>,
    pub rendered_body: String,
    pub slide: bool,
    pub tags: Vec<String>,
    pub title: String,
}

#[derive(Debug, Deserialize)]
pub struct ShowQuery {
    pub basename: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PublishBody {
    pub basename: Option<String>,
}

pub async fn list_items(State(state): State<Arc<AppState>>) -> Response {
    match state.article_repo.load_items() {
        Ok(items) => {
            let mut private = Vec::new();
            let mut draft = Vec::new();
            let mut public = Vec::new();

            for item in &items {
                let vm = ItemViewModel::from(item);
                if item.id.is_some() {
                    if item.secret {
                        private.push(vm);
                    } else {
                        public.push(vm);
                    }
                } else {
                    draft.push(vm);
                }
            }

            Json(ItemsListResponse {
                private,
                draft,
                public,
            })
            .into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "message": e.to_string() })),
        )
            .into_response(),
    }
}

pub async fn create_item(State(state): State<Arc<AppState>>) -> Response {
    match state.article_repo.create_new_article(None) {
        Ok(Some(basename)) => Json(json!({ "basename": basename })).into_response(),
        Ok(None) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "message": "Failed to create article" })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "message": e.to_string() })),
        )
            .into_response(),
    }
}

pub async fn show_item(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<ShowQuery>,
) -> Response {
    let item_res = if id == "show" {
        match query.basename.as_deref() {
            Some(b) => state.article_repo.load_item_by_basename(b),
            None => Ok(None),
        }
    } else {
        state.article_repo.load_item_by_item_id(&id)
    };

    let item = match item_res {
        Ok(Some(i)) => i,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "message": "Not found" })),
            )
                .into_response();
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "message": e.to_string() })),
            )
                .into_response();
        }
    };

    let type_errors = check_frontmatter_type(&item.raw_frontmatter);
    if !type_errors.is_empty() {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "errorMessages": type_errors })),
        )
            .into_response();
    }

    let rendered_body = match state.api.preview(&item.raw_body).await {
        Ok(html) => html,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "message": e.to_string() })),
            )
                .into_response();
        }
    };

    let mut error_messages = validate_item(&item);

    let posting_campaign = if let Some(ref uuid) = item.posting_campaign_uuid {
        match state.api.posting_campaign(uuid).await {
            Ok(c) => Some(PostingCampaignViewModel {
                title: c.title,
                link_url: c.link_url,
                agreed: item.agreed_posting_campaign_term,
            }),
            Err(_) => {
                error_messages.push(
                    "指定されたposting_campaign_uuidのキャンペーンが見つかりませんでした"
                        .to_string(),
                );
                None
            }
        }
    } else {
        None
    };

    let qiita_item_url = if let Some(ref item_id) = item.id {
        if let Ok(user_id) = state.get_current_user_id().await {
            let domain = Config::qiita_domain();
            let seg = if item.secret { "private" } else { "items" };
            Some(format!("https://{domain}/{user_id}/{seg}/{item_id}"))
        } else {
            None
        }
    } else {
        None
    };

    Json(ItemsShowViewModel {
        error_messages,
        is_older_than_remote: item.is_older_than_remote,
        item_path: item.item_path,
        modified: item.modified,
        organization_url_name: item.organization_url_name,
        posting_campaign,
        secret: item.secret,
        published: item.published,
        qiita_item_url,
        rendered_body,
        slide: item.slide,
        tags: item.tags,
        title: item.title,
    })
    .into_response()
}

pub async fn publish_item(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<PublishBody>,
) -> Response {
    let item_res = if id == "post" {
        match body.basename.as_deref() {
            Some(b) if !b.is_empty() => state.article_repo.load_item_by_basename(b),
            _ => Ok(None),
        }
    } else {
        state.article_repo.load_item_by_item_id(&id)
    };

    let item = match item_res {
        Ok(Some(i)) => i,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "message": "Not found" })),
            )
                .into_response();
        }
        Err(_) => return Json(json!({ "success": false })).into_response(),
    };

    let req = item.to_post_request();
    let result = if let Some(ref existing_id) = item.id {
        match state.api.patch_item(existing_id, &req).await {
            Ok(resp) => state.article_repo.save_item(&resp, true).map(|_| resp.id),
            Err(e) => Err(e),
        }
    } else {
        match state.api.post_item(&req).await {
            Ok(resp) => state
                .article_repo
                .update_item_uuid(&item.name, &resp.id)
                .and_then(|_| state.article_repo.save_item(&resp, true))
                .map(|_| resp.id),
            Err(e) => Err(e),
        }
    };

    match result {
        Ok(uuid) => Json(json!({ "success": true, "uuid": uuid })).into_response(),
        Err(_) => Json(json!({ "success": false })).into_response(),
    }
}
