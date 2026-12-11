use std::fs;
use std::process::Command;

use axum::Json;
use axum::Router;
use axum::http::StatusCode;
use axum::routing::{get, patch, post};
use serde_json::{Value, json};
use tempfile::tempdir;
use tokio::net::TcpListener;

fn qiita_bin() -> &'static str {
    env!("CARGO_BIN_EXE_qiita")
}

#[test]
fn cli_version_and_help_and_unknown_command() {
    let out = Command::new(qiita_bin()).arg("version").output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "1.13.0");

    let out = Command::new(qiita_bin()).arg("--version").output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "1.13.0");

    let out = Command::new(qiita_bin()).arg("--help").output().unwrap();
    assert!(out.status.success());
    let help = String::from_utf8_lossy(&out.stdout);
    assert!(help.contains("qiita <COMMAND> [<OPTIONS>]"));
    assert!(help.contains("posting-campaigns"));

    let out = Command::new(qiita_bin())
        .arg("nonexistent")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("Unknown command 'nonexistent'"));
}

#[test]
fn cli_init_and_new_article_and_slide() {
    let dir = tempdir().unwrap();

    // init
    let out = Command::new(qiita_bin())
        .arg("init")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(dir.path().join(".github/workflows/publish.yml").exists());
    assert!(dir.path().join(".gitignore").exists());
    assert!(dir.path().join("qiita.config.json").exists());

    // new article (auto name & custom name)
    let out = Command::new(qiita_bin())
        .args(["new", "--root", dir.path().to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("created: newArticle001.md"));
    assert!(dir.path().join("public/newArticle001.md").exists());

    // new slide
    let out = Command::new(qiita_bin())
        .args([
            "new",
            "--slide",
            "talks/rust-demo",
            "--root",
            dir.path().to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let slide_path = dir.path().join("public/talks/rust-demo.md");
    assert!(slide_path.exists());
    let content = fs::read_to_string(&slide_path).unwrap();
    assert!(content.contains("marp: true"));
    assert!(content.contains("title: rust-demo"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cli_pull_publish_and_posting_campaigns_against_mock_api() {
    let app =
        Router::new()
            .route(
                "/api/v2/authenticated_user/items",
                get(
                    |axum::extract::Query(q): axum::extract::Query<
                        std::collections::HashMap<String, String>,
                    >| async move {
                        if q.get("page").map(String::as_str) == Some("1") {
                            Json(json!([
                                {
                                    "id": "remote001",
                                    "title": "Remote Article",
                                    "body": "# From Qiita",
                                    "tags": [{ "name": "Rust", "versions": [] }],
                                    "private": false,
                                    "organization_url_name": null,
                                    "coediting": false,
                                    "created_at": "2026-01-01T00:00:00+09:00",
                                    "updated_at": "2026-01-01T00:00:00+09:00",
                                    "slide": false,
                                    "posting_campaign_uuid": null
                                }
                            ]))
                        } else {
                            Json(json!([]))
                        }
                    },
                ),
            )
            .route(
                "/api/v2/authenticated_user/slides",
                get(|| async {
                    (
                        StatusCode::FORBIDDEN,
                        Json(json!({ "type": "beta_feature_required", "message": "beta only" })),
                    )
                }),
            )
            .route(
                "/api/v2/items",
                post(|Json(body): Json<Value>| async move {
                    Json(json!({
                        "id": "posted999",
                        "title": body["title"],
                        "body": body["body"],
                        "tags": body["tags"],
                        "private": body["private"],
                        "organization_url_name": body["organization_url_name"],
                        "coediting": false,
                        "created_at": "2026-01-03T00:00:00+09:00",
                        "updated_at": "2026-01-03T00:00:00+09:00",
                        "slide": body["slide"],
                        "posting_campaign_uuid": null
                    }))
                }),
            )
            .route(
                "/api/v2/items/{id}",
                patch(
                    |axum::extract::Path(id): axum::extract::Path<String>,
                     Json(body): Json<Value>| async move {
                        Json(json!({
                            "id": id,
                            "title": body["title"],
                            "body": body["body"],
                            "tags": body["tags"],
                            "private": body["private"],
                            "organization_url_name": body["organization_url_name"],
                            "coediting": false,
                            "created_at": "2026-01-01T00:00:00+09:00",
                            "updated_at": "2026-01-04T00:00:00+09:00",
                            "slide": body["slide"],
                            "posting_campaign_uuid": null
                        }))
                    },
                ),
            )
            .route(
                "/api/v2/posting-campaigns",
                get(|| async {
                    Json(json!([
                        {
                            "uuid": "camp-1",
                            "title": "Rust Campaign",
                            "start_at": "2020-01-01T00:00:00+09:00",
                            "end_at": "2030-12-31T23:59:00+09:00",
                            "link_url": "https://qiita.com/official-events/camp-1",
                            "term_url": "https://qiita.com/terms/camp-1"
                        }
                    ]))
                }),
            );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let mock_domain = format!("http://{addr}");

    let server_handle = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let dir = tempdir().unwrap();

    // 1. pull
    let out = Command::new(qiita_bin())
        .args(["pull", "--root", dir.path().to_str().unwrap()])
        .env("QIITA_TOKEN", "test-token")
        .env("QIITA_DOMAIN", &mock_domain)
        .env_remove("HTTP_PROXY")
        .env_remove("http_proxy")
        .env_remove("HTTPS_PROXY")
        .env_remove("https_proxy")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let pulled = dir.path().join("public/remote001.md");
    assert!(pulled.exists());
    assert!(
        fs::read_to_string(&pulled)
            .unwrap()
            .contains("# From Qiita")
    );

    // 2. publish new local article
    let new_article = dir.path().join("public/local_draft.md");
    fs::write(
        &new_article,
        "---\ntitle: Local Draft\ntags:\n  - Rust\nprivate: false\nupdated_at: ''\nid: null\norganization_url_name: null\nslide: false\nignorePublish: false\n---\n# Hello Rust\n",
    )
    .unwrap();

    let out = Command::new(qiita_bin())
        .args([
            "publish",
            "local_draft",
            "--root",
            dir.path().to_str().unwrap(),
        ])
        .env("QIITA_TOKEN", "test-token")
        .env("QIITA_DOMAIN", &mock_domain)
        .env_remove("HTTP_PROXY")
        .env_remove("http_proxy")
        .env_remove("HTTPS_PROXY")
        .env_remove("https_proxy")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Posted: local_draft -> posted999"));
    assert!(
        fs::read_to_string(&new_article)
            .unwrap()
            .contains("id: posted999")
    );

    // 3. posting-campaigns
    let out = Command::new(qiita_bin())
        .args(["posting-campaigns"])
        .env("QIITA_TOKEN", "test-token")
        .env("QIITA_DOMAIN", &mock_domain)
        .env_remove("HTTP_PROXY")
        .env_remove("http_proxy")
        .env_remove("HTTPS_PROXY")
        .env_remove("https_proxy")
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Rust Campaign"));
    assert!(stdout.contains("camp-1"));

    server_handle.abort();
}
