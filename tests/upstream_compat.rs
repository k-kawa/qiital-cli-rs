use std::collections::HashMap;
use std::fs;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::Json;
use axum::Router;
use axum::extract::{Path, Query};
use axum::http::StatusCode;
use axum::routing::{get, patch, post};
use serde_json::{Value, json};
use tempfile::tempdir;
use tokio::net::TcpListener;

fn qiita_cmd() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_qiita"));
    cmd.env_remove("HTTP_PROXY")
        .env_remove("http_proxy")
        .env_remove("HTTPS_PROXY")
        .env_remove("https_proxy")
        .env_remove("QIITA_TOKEN")
        .env_remove("QIITA_DOMAIN")
        .env_remove("QIITA_CLI_ITEMS_ROOT")
        .env_remove("QIITA_CLI_USER_CONFIG_DIR")
        .env_remove("XDG_CONFIG_HOME");
    cmd
}

#[test]
fn yaml_format_matches_gray_matter_and_prevents_article_slide_collision() {
    let dir = tempdir().unwrap();
    let root = dir.path().to_str().unwrap();

    // Create article -> verify 2-space sequence indent & exact key order
    let out = qiita_cmd()
        .args(["new", "sample", "--root", root])
        .output()
        .unwrap();
    assert!(out.status.success());
    let article_md = fs::read_to_string(dir.path().join("public/sample.md")).unwrap();
    assert!(article_md.contains("title: sample\n"));
    assert!(article_md.contains("tags:\n  - ''\n"), "got:\n{article_md}");
    assert!(article_md.contains("private: false\n"));
    assert!(article_md.contains("updated_at: ''\n"));
    assert!(article_md.contains("id: null\n"));
    assert!(article_md.contains("organization_url_name: null\n"));
    assert!(article_md.contains("slide: false\n"));
    assert!(article_md.contains("ignorePublish: false\n"));

    // Creating a slide with the same basename must fail without overwriting
    let out = qiita_cmd()
        .args(["new", "--slide", "sample", "--root", root])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("is already exist"));
    let still_article = fs::read_to_string(dir.path().join("public/sample.md")).unwrap();
    assert!(!still_article.contains("marp: true"));

    // Create slide -> verify visibility & marp formatting
    let out = qiita_cmd()
        .args(["new", "--slide", "deck", "--root", root])
        .output()
        .unwrap();
    assert!(out.status.success());
    let slide_md = fs::read_to_string(dir.path().join("public/deck.md")).unwrap();
    assert!(
        slide_md.contains("visibility:\n  type: public\n"),
        "got:\n{slide_md}"
    );
    assert!(slide_md.contains("marp: true\n"));
    assert!(slide_md.contains("theme: default\n"));

    // Creating an article with the same basename must fail without overwriting
    let out = qiita_cmd()
        .args(["new", "deck", "--root", root])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("is already exist"));
    assert!(
        fs::read_to_string(dir.path().join("public/deck.md"))
            .unwrap()
            .contains("marp: true")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn validation_tiers_tag_order_ignore_publish_and_non_beta_gating() {
    let post_calls = Arc::new(AtomicUsize::new(0));
    let post_calls_clone = post_calls.clone();

    let app = Router::new()
        .route(
            "/api/v2/authenticated_user/items",
            get(|Query(q): Query<HashMap<String, String>>| async move {
                if q.get("page").map(String::as_str) == Some("1") {
                    Json(json!([
                        {
                            "id": "synced1",
                            "title": "Synced",
                            "body": "# Body",
                            "tags": [{ "name": "Ruby", "versions": [] }, { "name": "Rails", "versions": [] }],
                            "private": false,
                            "organization_url_name": null,
                            "coediting": false,
                            "created_at": "2026-01-01T00:00:00+09:00",
                            "updated_at": "2026-01-05T00:00:00+09:00",
                            "slide": false,
                            "posting_campaign_uuid": null
                        },
                        {
                            "id": "priv1",
                            "title": "Secret",
                            "body": "# Secret",
                            "tags": [{ "name": "Rust", "versions": [] }],
                            "private": true,
                            "organization_url_name": null,
                            "coediting": false,
                            "created_at": "2026-01-01T00:00:00+09:00",
                            "updated_at": "2026-01-05T00:00:00+09:00",
                            "slide": false,
                            "posting_campaign_uuid": null
                        }
                    ]))
                } else {
                    Json(json!([]))
                }
            }),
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
            post(move |Json(body): Json<Value>| {
                let calls = post_calls_clone.clone();
                async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    Json(json!({
                        "id": "created1",
                        "title": body["title"],
                        "body": body["body"],
                        "tags": body["tags"],
                        "private": body["private"],
                        "organization_url_name": body["organization_url_name"],
                        "coediting": false,
                        "created_at": "2026-01-06T00:00:00+09:00",
                        "updated_at": "2026-01-06T00:00:00+09:00",
                        "slide": body["slide"],
                        "posting_campaign_uuid": null
                    }))
                }
            }),
        )
        .route(
            "/api/v2/items/{id}",
            patch(|Path(id): Path<String>, Json(body): Json<Value>| async move {
                Json(json!({
                    "id": id,
                    "title": body["title"],
                    "body": body["body"],
                    "tags": body["tags"],
                    "private": body["private"],
                    "organization_url_name": body["organization_url_name"],
                    "coediting": false,
                    "created_at": "2026-01-01T00:00:00+09:00",
                    "updated_at": "2026-01-06T00:00:00+09:00",
                    "slide": body["slide"],
                    "posting_campaign_uuid": null
                }))
            }),
        );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mock_domain = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let dir = tempdir().unwrap();
    let root = dir.path().to_str().unwrap();

    // 1. pull (non-beta, includePrivate: false default) -> skips private, no slide message
    let out = qiita_cmd()
        .args(["pull", "--root", root, "--config", root])
        .env("QIITA_TOKEN", "tok")
        .env("QIITA_DOMAIN", &mock_domain)
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Sync local articles from Qiita"));
    assert!(!stdout.contains("Sync local slides from Qiita"));
    assert!(dir.path().join("public/synced1.md").exists());
    assert!(!dir.path().join("public/priv1.md").exists());

    // 2. publish --all with no changes -> Nothing to publish
    let out = qiita_cmd()
        .args(["publish", "--all", "--root", root, "--config", root])
        .env("QIITA_TOKEN", "tok")
        .env("QIITA_DOMAIN", &mock_domain)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("Nothing to publish"));

    // 3. Tier 1 short-circuit: tags is string -> only type error, NOT value error
    fs::write(
        dir.path().join("public/bad_type.md"),
        "---\ntitle: ''\ntags: qiita\nprivate: false\nupdated_at: ''\nid: null\norganization_url_name: null\nslide: false\n---\n\n",
    )
    .unwrap();
    let out = qiita_cmd()
        .args(["publish", "bad_type", "--root", root, "--config", root])
        .env("QIITA_TOKEN", "tok")
        .env("QIITA_DOMAIN", &mock_domain)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("tagsは配列で入力してください"));
    assert!(!stderr.contains("タイトルを入力してください"));
    assert_eq!(post_calls.load(Ordering::SeqCst), 0);
    fs::remove_file(dir.path().join("public/bad_type.md")).unwrap();

    // 4. Tier 2 validation: private + organization_url_name & campaign without agreement
    fs::write(
        dir.path().join("public/bad_val.md"),
        "---\ntitle: Valid\ntags:\n  - Rust\nprivate: true\nupdated_at: ''\nid: null\norganization_url_name: my-org\nslide: false\nposting_campaign_uuid: camp-1\nagreed_posting_campaign_term: false\n---\n# Body\n",
    )
    .unwrap();
    let out = qiita_cmd()
        .args(["publish", "bad_val", "--root", root, "--config", root])
        .env("QIITA_TOKEN", "tok")
        .env("QIITA_DOMAIN", &mock_domain)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("限定共有記事にOrganizationを紐付けることはできません"));
    assert!(stderr.contains("限定共有記事にキャンペーンを紐付けることはできません"));
    assert!(stderr.contains("キャンペーンに参加するには規約への同意が必要です"));
    fs::remove_file(dir.path().join("public/bad_val.md")).unwrap();

    // 5. Tag order difference triggers update
    let swapped = fs::read_to_string(dir.path().join("public/synced1.md"))
        .unwrap()
        .replace("  - Ruby\n  - Rails", "  - Rails\n  - Ruby");
    fs::write(dir.path().join("public/synced1.md"), swapped).unwrap();
    let out = qiita_cmd()
        .args(["publish", "--all", "--root", root, "--config", root])
        .env("QIITA_TOKEN", "tok")
        .env("QIITA_DOMAIN", &mock_domain)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("Updated: synced1 -> synced1"));

    // 6. Non-beta user: slide with --all logs skip & exits 0; explicit slide exits 1
    let out = qiita_cmd()
        .args(["new", "--slide", "deck", "--root", root])
        .output()
        .unwrap();
    assert!(out.status.success());

    let out = qiita_cmd()
        .args(["publish", "--all", "--root", root, "--config", root])
        .env("QIITA_TOKEN", "tok")
        .env("QIITA_DOMAIN", &mock_domain)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains(
        "Skip publishing slides: the slide feature is only available to Qiita beta users"
    ));

    let out = qiita_cmd()
        .args(["publish", "deck", "--root", root, "--config", root])
        .env("QIITA_TOKEN", "tok")
        .env("QIITA_DOMAIN", &mock_domain)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains(
        "Error: 'deck' is a slide, but the slide feature is only available to Qiita beta users"
    ));

    // 7. includePrivate: true in qiita.config.json downloads private article
    fs::write(
        dir.path().join("qiita.config.json"),
        r#"{"includePrivate": true, "host": "localhost", "port": 8888}"#,
    )
    .unwrap();
    let out = qiita_cmd()
        .args(["pull", "--root", root, "--config", root])
        .env("QIITA_TOKEN", "tok")
        .env("QIITA_DOMAIN", &mock_domain)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(dir.path().join("public/priv1.md").exists());

    server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn beta_slide_pull_and_publish_strips_reserved_keys() {
    let received_body = Arc::new(tokio::sync::Mutex::new(String::new()));
    let received_body_clone = received_body.clone();

    let app = Router::new()
        .route(
            "/api/v2/authenticated_user/items",
            get(|| async { Json(json!([])) }),
        )
        .route(
            "/api/v2/authenticated_user/slides",
            get(|Query(q): Query<HashMap<String, String>>| async move {
                if q.get("page").map(String::as_str) == Some("1") {
                    Json(json!([
                        {
                            "uuid": "remote-slide-1",
                            "title": "Remote Deck",
                            "markdown": "# Slide 1\n\n---\n\n# Slide 2",
                            "description_markdown": "desc",
                            "visibility": { "type": "public" },
                            "updated_at": "2026-01-01T00:00:00+09:00"
                        }
                    ]))
                } else {
                    Json(json!([]))
                }
            }),
        )
        .route(
            "/api/v2/slides",
            post(move |Json(body): Json<Value>| {
                let rec = received_body_clone.clone();
                async move {
                    *rec.lock().await = body["body"].as_str().unwrap_or("").to_string();
                    Json(json!({
                        "uuid": "new-slide-uuid",
                        "title": body["title"],
                        "markdown": body["body"],
                        "description_markdown": body["description"],
                        "visibility": body["visibility"],
                        "updated_at": "2026-01-02T00:00:00+09:00"
                    }))
                }
            }),
        );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mock_domain = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let dir = tempdir().unwrap();
    let root = dir.path().to_str().unwrap();

    // 1. pull -> downloads remote slide into public/slides/remote-slide-1.md and adds marp: true
    let out = qiita_cmd()
        .args(["pull", "--root", root, "--config", root])
        .env("QIITA_TOKEN", "tok")
        .env("QIITA_DOMAIN", &mock_domain)
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Sync local slides from Qiita"));
    let pulled_slide =
        fs::read_to_string(dir.path().join("public/slides/remote-slide-1.md")).unwrap();
    assert!(pulled_slide.contains("marp: true"));
    assert!(pulled_slide.contains("id: remote-slide-1"));

    // 2. create & publish new slide -> strips reserved keys from API body & writes id back
    let out = qiita_cmd()
        .args(["new", "--slide", "my-talk", "--root", root])
        .output()
        .unwrap();
    assert!(out.status.success());

    let out = qiita_cmd()
        .args(["publish", "my-talk", "--root", root, "--config", root])
        .env("QIITA_TOKEN", "tok")
        .env("QIITA_DOMAIN", &mock_domain)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("Posted (slide): my-talk -> new-slide-uuid")
    );

    let sent = received_body.lock().await.clone();
    assert!(sent.contains("marp: true"));
    assert!(sent.contains("theme: default"));
    assert!(!sent.contains("ignorePublish"));
    assert!(!sent.contains("visibility"));

    let updated_local = fs::read_to_string(dir.path().join("public/my-talk.md")).unwrap();
    assert!(updated_local.contains("id: new-slide-uuid"));

    server.abort();
}
