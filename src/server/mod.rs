pub mod api_assets;
pub mod api_items;
pub mod api_slides;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderValue, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use notify::{Event, EventKind, RecursiveMode, Watcher};
use tokio::net::TcpListener;
use tokio::sync::{OnceCell, broadcast};

use crate::api::QiitaApi;
use crate::article::ArticleRepo;
use crate::config::UserConfig;
use crate::errors::QiitaError;
use crate::slide::SlideRepo;

pub const INDEX_HTML: &str = include_str!("ui/index.html");
pub const APP_CSS: &str = include_str!("ui/app.css");
pub const APP_JS: &str = include_str!("ui/app.js");

pub struct AppState {
    pub api: QiitaApi,
    pub article_repo: ArticleRepo,
    pub slide_repo: SlideRepo,
    pub slide_feature_available: bool,
    pub current_user_id: OnceCell<String>,
    pub asset_urls: OnceCell<HashMap<String, String>>,
    pub reload_tx: broadcast::Sender<()>,
}

impl AppState {
    pub async fn get_current_user_id(&self) -> Result<String, QiitaError> {
        let id = self
            .current_user_id
            .get_or_try_init(|| async {
                let user = self.api.authenticated_user().await?;
                Ok::<String, QiitaError>(user.id)
            })
            .await?;
        Ok(id.clone())
    }

    pub async fn get_asset_urls(&self) -> Result<HashMap<String, String>, QiitaError> {
        let urls = self
            .asset_urls
            .get_or_try_init(|| async { self.api.get_asset_urls().await })
            .await?;
        Ok(urls.clone())
    }
}

async fn root_or_ws(
    ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
    State(state): State<Arc<AppState>>,
) -> Response {
    if let Ok(ws) = ws {
        return ws.on_upgrade(move |socket| handle_ws(socket, state));
    }
    Html(INDEX_HTML).into_response()
}

async fn handle_ws(mut socket: WebSocket, state: Arc<AppState>) {
    let mut rx = state.reload_tx.subscribe();
    loop {
        tokio::select! {
            res = rx.recv() => {
                match res {
                    Ok(()) => {
                        if socket.send(Message::Text("local changed".into())).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        if socket.send(Message::Text("local changed".into())).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }
}

async fn serve_css() -> Response {
    let mut resp = APP_CSS.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/css; charset=utf-8"),
    );
    resp
}

async fn serve_js() -> Response {
    let mut resp = APP_JS.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/javascript; charset=utf-8"),
    );
    resp
}

async fn spa_fallback() -> Html<&'static str> {
    Html(INDEX_HTML)
}

pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(root_or_ws))
        .route("/__static/app.css", get(serve_css))
        .route("/__static/app.js", get(serve_js))
        .route(
            "/api/items",
            get(api_items::list_items).post(api_items::create_item),
        )
        .route(
            "/api/items/{id}",
            get(api_items::show_item).post(api_items::publish_item),
        )
        .route(
            "/api/slides",
            get(api_slides::list_slides).post(api_slides::create_slide),
        )
        .route(
            "/api/slides/{id}",
            get(api_slides::show_slide).post(api_slides::publish_slide),
        )
        .route("/api/readme", get(api_assets::get_readme))
        .route("/assets/{name}", get(api_assets::redirect_asset))
        .route("/emoji/{*q}", get(api_assets::redirect_emoji))
        .fallback(get(spa_fallback))
        .with_state(state)
}

fn should_ignore_path(path: &std::path::Path, remote_dir: &std::path::Path) -> bool {
    if path.starts_with(remote_dir) {
        return true;
    }
    for comp in path.components() {
        let s = comp.as_os_str().to_string_lossy();
        if s == "node_modules" || s == ".git" || s == ".remote" {
            return true;
        }
    }
    false
}

fn start_file_watcher(
    watch_root: PathBuf,
    remote_dir: PathBuf,
    reload_tx: broadcast::Sender<()>,
) -> Result<notify::RecommendedWatcher, QiitaError> {
    let mut watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
        if let Ok(event) = res {
            let relevant_kind = matches!(
                event.kind,
                EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
            );
            if relevant_kind
                && event
                    .paths
                    .iter()
                    .any(|p| !should_ignore_path(p, &remote_dir))
            {
                let _ = reload_tx.send(());
            }
        }
    })
    .map_err(|e| QiitaError::Other(format!("Failed to create file watcher: {e}")))?;

    watcher
        .watch(&watch_root, RecursiveMode::Recursive)
        .map_err(|e| QiitaError::Other(format!("Failed to watch directory: {e}")))?;

    Ok(watcher)
}

fn format_preview_url(addr: SocketAddr) -> String {
    match addr {
        SocketAddr::V4(v4) => format!("http://{}:{}", v4.ip(), v4.port()),
        SocketAddr::V6(v6) => format!("http://[{}]:{}", v6.ip(), v6.port()),
    }
}

pub async fn start_server(
    api: QiitaApi,
    article_repo: ArticleRepo,
    slide_repo: SlideRepo,
    user_config: UserConfig,
    slide_feature_available: bool,
) -> Result<(), QiitaError> {
    let (reload_tx, _) = broadcast::channel::<()>(64);
    let watch_root = article_repo.root_path().to_path_buf();
    let remote_dir = article_repo.remote_path().to_path_buf();

    let state = Arc::new(AppState {
        api,
        article_repo,
        slide_repo,
        slide_feature_available,
        current_user_id: OnceCell::new(),
        asset_urls: OnceCell::new(),
        reload_tx: reload_tx.clone(),
    });

    let app = build_router(state);
    let bind_addr = format!("{}:{}", user_config.host, user_config.port);
    let listener = TcpListener::bind(&bind_addr).await?;
    let local_addr = listener.local_addr()?;
    let url = format_preview_url(local_addr);

    println!("Preview: {url}");
    let _ = open::that(&url);

    let _watcher = start_file_watcher(watch_root, remote_dir, reload_tx)?;

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tempfile::tempdir;
    use tower::ServiceExt;

    fn test_state(dir: &std::path::Path, slide_available: bool) -> Arc<AppState> {
        let (reload_tx, _) = broadcast::channel::<()>(16);
        Arc::new(AppState {
            api: QiitaApi::new("dummy", Some("http://127.0.0.1:1"), false).unwrap(),
            article_repo: ArticleRepo::build(dir).unwrap(),
            slide_repo: SlideRepo::build(dir),
            slide_feature_available: slide_available,
            current_user_id: OnceCell::new(),
            asset_urls: OnceCell::new(),
            reload_tx,
        })
    }

    #[tokio::test]
    async fn serves_spa_and_items_and_emoji_redirect() {
        let dir = tempdir().unwrap();
        let state = test_state(dir.path(), false);
        let app = build_router(state);

        // Root HTML
        let resp = app
            .clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // Create item via POST /api/items
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/items")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // List items via GET /api/items
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/items")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // Slides return 404 when beta feature is disabled
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/slides")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);

        // Emoji redirect (302 Found, matching Express res.redirect)
        let resp = app
            .oneshot(
                Request::builder()
                    .uri("/emoji/unicode/1f600.png")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FOUND);
        assert_eq!(
            resp.headers().get(header::LOCATION).unwrap(),
            "https://cdn.qiita.com/emoji/unicode/1f600.png"
        );
    }

    #[tokio::test]
    async fn serves_slides_when_beta_available() {
        let dir = tempdir().unwrap();
        let state = test_state(dir.path(), true);
        let app = build_router(state);

        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/slides")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        let resp = app
            .oneshot(
                Request::builder()
                    .uri("/api/slides")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }
}
