use std::collections::HashMap;

use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue, USER_AGENT};
use reqwest::{Client, Method, StatusCode};
use serde::{Deserialize, Serialize};

use crate::config::{Config, PACKAGE_VERSION, USER_AGENT_NAME};
use crate::errors::QiitaError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthenticatedUser {
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiTag {
    pub name: String,
    #[serde(default)]
    pub versions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiItem {
    pub id: String,
    pub title: String,
    pub body: String,
    pub tags: Vec<ApiTag>,
    pub private: bool,
    pub organization_url_name: Option<String>,
    #[serde(default)]
    pub coediting: bool,
    #[serde(default)]
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub slide: bool,
    #[serde(default)]
    pub posting_campaign_uuid: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SlideVisibility {
    #[serde(rename = "type")]
    pub visibility_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url_names: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiSlide {
    pub uuid: String,
    pub title: String,
    pub markdown: String,
    #[serde(default)]
    pub description_markdown: Option<String>,
    pub visibility: SlideVisibility,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlidePreviewPage {
    pub html: String,
    #[serde(default)]
    pub speaker_note: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlidePreviewResponse {
    pub pages: Vec<SlidePreviewPage>,
    pub css: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostingCampaign {
    pub uuid: String,
    pub title: String,
    pub start_at: String,
    pub end_at: String,
    pub link_url: String,
    pub term_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PostItemRequest {
    pub body: String,
    pub title: String,
    pub tags: Vec<ApiTag>,
    pub private: bool,
    pub organization_url_name: Option<String>,
    pub slide: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub posting_campaign_uuid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agreed_posting_campaign_term: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PostSlideRequest {
    pub title: String,
    pub body: String,
    pub description: String,
    pub visibility: SlideVisibility,
}

#[derive(Debug, Clone)]
pub struct QiitaApi {
    client: Client,
    base_url: String,
    verbose: bool,
}

impl QiitaApi {
    pub fn new(token: &str, domain: Option<&str>, verbose: bool) -> Result<Self, QiitaError> {
        let domain_str = domain
            .map(|d| d.to_string())
            .unwrap_or_else(Config::qiita_domain);
        let base_url = if domain_str.starts_with("http://") || domain_str.starts_with("https://") {
            domain_str.trim_end_matches('/').to_string()
        } else {
            format!("https://{domain_str}")
        };

        let mut headers = HeaderMap::new();
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {token}"))
                .map_err(|e| QiitaError::Other(e.to_string()))?,
        );
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers.insert(
            USER_AGENT,
            HeaderValue::from_str(&format!("{USER_AGENT_NAME}/{PACKAGE_VERSION}"))
                .map_err(|e| QiitaError::Other(e.to_string()))?,
        );

        let client = Client::builder()
            .default_headers(headers)
            .build()
            .map_err(|e| QiitaError::Fetch(e.to_string()))?;

        Ok(Self {
            client,
            base_url,
            verbose,
        })
    }

    pub fn from_config(config: &Config) -> Result<Self, QiitaError> {
        let cred = config.get_credential()?;
        Self::new(&cred.access_token, None, config.verbose)
    }

    async fn request_text<B: Serialize>(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&B>,
    ) -> Result<String, QiitaError> {
        let url = format!("{}{}", self.base_url, path);
        if self.verbose {
            eprintln!("[qiita-api] {} {}", method, url);
        }

        let mut req = self.client.request(method.clone(), &url);
        if !query.is_empty() {
            req = req.query(query);
        }
        if let Some(b) = body {
            req = req.json(b);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| QiitaError::Fetch(e.to_string()))?;

        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| QiitaError::Fetch(e.to_string()))?;

        if self.verbose {
            eprintln!("[qiita-api] status={} len={}", status, text.len());
        }

        if status.is_success() {
            return Ok(text);
        }

        let snippet: String = text.chars().take(100).collect();
        Err(match status {
            StatusCode::BAD_REQUEST => QiitaError::BadRequest(snippet),
            StatusCode::UNAUTHORIZED => QiitaError::Unauthorized(snippet),
            StatusCode::FORBIDDEN => {
                let is_beta = serde_json::from_str::<serde_json::Value>(&text)
                    .ok()
                    .and_then(|v| v.get("type").and_then(|t| t.as_str()).map(String::from))
                    .as_deref()
                    == Some("beta_feature_required");
                if is_beta {
                    QiitaError::BetaFeatureRequired(snippet)
                } else {
                    QiitaError::Forbidden(snippet)
                }
            }
            StatusCode::NOT_FOUND => QiitaError::NotFound(snippet),
            StatusCode::UNPROCESSABLE_ENTITY => QiitaError::UnprocessableEntity(snippet),
            StatusCode::TOO_MANY_REQUESTS => QiitaError::RateLimit(snippet),
            StatusCode::INTERNAL_SERVER_ERROR => QiitaError::InternalServer(snippet),
            _ => QiitaError::Unknown(format!("HTTP {}: {}", status.as_u16(), snippet)),
        })
    }

    async fn request_json<T: for<'de> Deserialize<'de>, B: Serialize>(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&B>,
    ) -> Result<T, QiitaError> {
        let text = self.request_text(method, path, query, body).await?;
        serde_json::from_str(&text).map_err(QiitaError::Json)
    }

    pub async fn authenticated_user(&self) -> Result<AuthenticatedUser, QiitaError> {
        self.request_json::<AuthenticatedUser, ()>(
            Method::GET,
            "/api/v2/authenticated_user",
            &[],
            None,
        )
        .await
    }

    pub async fn authenticated_user_items(
        &self,
        page: u32,
        per_page: u32,
    ) -> Result<Vec<ApiItem>, QiitaError> {
        self.request_json::<Vec<ApiItem>, ()>(
            Method::GET,
            "/api/v2/authenticated_user/items",
            &[
                ("page", page.to_string()),
                ("per_page", per_page.to_string()),
            ],
            None,
        )
        .await
    }

    pub async fn authenticated_user_slides(
        &self,
        page: u32,
        per_page: u32,
    ) -> Result<Vec<ApiSlide>, QiitaError> {
        self.request_json::<Vec<ApiSlide>, ()>(
            Method::GET,
            "/api/v2/authenticated_user/slides",
            &[
                ("page", page.to_string()),
                ("per_page", per_page.to_string()),
            ],
            None,
        )
        .await
    }

    pub async fn post_item(&self, req: &PostItemRequest) -> Result<ApiItem, QiitaError> {
        self.request_json(Method::POST, "/api/v2/items", &[], Some(req))
            .await
    }

    pub async fn patch_item(
        &self,
        uuid: &str,
        req: &PostItemRequest,
    ) -> Result<ApiItem, QiitaError> {
        self.request_json(
            Method::PATCH,
            &format!("/api/v2/items/{uuid}"),
            &[],
            Some(req),
        )
        .await
    }

    pub async fn post_slide(&self, req: &PostSlideRequest) -> Result<ApiSlide, QiitaError> {
        self.request_json(Method::POST, "/api/v2/slides", &[], Some(req))
            .await
    }

    pub async fn patch_slide(
        &self,
        uuid: &str,
        req: &PostSlideRequest,
    ) -> Result<ApiSlide, QiitaError> {
        self.request_json(
            Method::PATCH,
            &format!("/api/v2/slides/{uuid}"),
            &[],
            Some(req),
        )
        .await
    }

    pub async fn preview(&self, raw_body: &str) -> Result<String, QiitaError> {
        #[derive(Serialize)]
        struct Body<'a> {
            parser_type: &'static str,
            raw_body: &'a str,
        }
        let text = self
            .request_text(
                Method::POST,
                "/api/preview",
                &[],
                Some(&Body {
                    parser_type: "qiita_cli",
                    raw_body,
                }),
            )
            .await?;
        // Upstream tries JSON.parse and falls back to raw string
        if let Ok(serde_json::Value::String(s)) = serde_json::from_str(&text) {
            Ok(s)
        } else {
            Ok(text)
        }
    }

    pub async fn preview_slide(&self, raw_body: &str) -> Result<SlidePreviewResponse, QiitaError> {
        #[derive(Serialize)]
        struct Body<'a> {
            body: &'a str,
        }
        self.request_json(
            Method::POST,
            "/api/v2/slide_previews",
            &[],
            Some(&Body { body: raw_body }),
        )
        .await
    }

    pub async fn posting_campaigns(
        &self,
        page: u32,
        per_page: u32,
    ) -> Result<Vec<PostingCampaign>, QiitaError> {
        self.request_json::<Vec<PostingCampaign>, ()>(
            Method::GET,
            "/api/v2/posting-campaigns",
            &[
                ("page", page.to_string()),
                ("per_page", per_page.to_string()),
            ],
            None,
        )
        .await
    }

    pub async fn posting_campaign(&self, uuid: &str) -> Result<PostingCampaign, QiitaError> {
        self.request_json::<PostingCampaign, ()>(
            Method::GET,
            &format!("/api/v2/posting-campaigns/{uuid}"),
            &[],
            None,
        )
        .await
    }

    pub async fn get_asset_urls(&self) -> Result<HashMap<String, String>, QiitaError> {
        self.request_json::<HashMap<String, String>, ()>(
            Method::GET,
            "/api/qiita-cli/assets",
            &[],
            None,
        )
        .await
    }
}
