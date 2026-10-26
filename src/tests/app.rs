/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use super::{ResponseHeaderPolicy, apply_response_headers, response_header_policy};
use axum::http::{HeaderMap, HeaderValue, header};

#[test]
fn classifies_assets_and_icons_as_static_assets() {
    for path in [
        "/assets/app.js",
        "/assets",
        "/favicon.ico",
        "/icons/favicon.svg",
        "/icons/missing.svg",
    ] {
        assert_eq!(
            response_header_policy(path),
            ResponseHeaderPolicy::StaticAsset
        );
    }
}

#[test]
fn classifies_file_routes_as_files() {
    for path in ["/f", "/f/token/image.png"] {
        assert_eq!(response_header_policy(path), ResponseHeaderPolicy::File);
    }
}

#[test]
fn classifies_other_routes_as_application() {
    for path in [
        "/",
        "/api/auth/me",
        "/api/auth/session",
        "/static/missing.css",
        "/files/legacy/image.png",
        "/unknown",
    ] {
        assert_eq!(
            response_header_policy(path),
            ResponseHeaderPolicy::Application
        );
    }
}

#[test]
fn static_asset_policy_only_adds_nosniff() {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=3600"),
    );

    apply_response_headers(ResponseHeaderPolicy::StaticAsset, &mut headers);

    assert_eq!(headers.len(), 2);
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert!(!headers.contains_key("x-frame-options"));
    assert!(!headers.contains_key("cross-origin-opener-policy"));
    assert!(!headers.contains_key("cross-origin-resource-policy"));
    assert!(!headers.contains_key("referrer-policy"));
    assert!(!headers.contains_key("permissions-policy"));
}

#[test]
fn file_policy_keeps_file_headers_without_document_policies() {
    let mut headers = HeaderMap::new();
    headers.insert(
        "content-security-policy",
        HeaderValue::from_static("default-src 'none'; sandbox"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"manual.pdf\""),
    );

    apply_response_headers(ResponseHeaderPolicy::File, &mut headers);

    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(
        headers["content-security-policy"],
        "default-src 'none'; sandbox"
    );
    assert!(headers.contains_key(header::CONTENT_DISPOSITION));
    assert!(!headers.contains_key("x-frame-options"));
    assert!(!headers.contains_key("cross-origin-opener-policy"));
    assert!(!headers.contains_key("cross-origin-resource-policy"));
    assert!(!headers.contains_key("referrer-policy"));
    assert!(!headers.contains_key("permissions-policy"));
}

#[test]
fn application_policy_preserves_handler_headers() {
    let mut headers = HeaderMap::new();
    headers.insert(
        "content-security-policy",
        HeaderValue::from_static("default-src 'none'; sandbox"),
    );

    apply_response_headers(ResponseHeaderPolicy::Application, &mut headers);

    assert_eq!(
        headers["content-security-policy"],
        "default-src 'none'; sandbox"
    );
    assert_eq!(headers["x-frame-options"], "DENY");
    assert_eq!(headers["cross-origin-opener-policy"], "same-origin");
    assert_eq!(headers["cross-origin-resource-policy"], "same-origin");
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(
        headers["referrer-policy"],
        "strict-origin-when-cross-origin"
    );
    assert!(headers.contains_key("permissions-policy"));
}

async fn test_state() -> crate::state::SharedState {
    use crate::{database::Database, state::AppState, storage::Storage};
    use std::{path::PathBuf, sync::Arc};

    let db = Database::connect("sqlite::memory:", 1).await.unwrap();
    crate::run_migrations(&db).await.unwrap();
    Arc::new(AppState::new(
        db,
        "test".to_owned(),
        Storage::Local {
            root: PathBuf::from("/tmp/rustpad-router-tests"),
        },
        20 * 1024 * 1024,
        false,
        5 * 1024 * 1024,
        300,
        None,
        None,
        false,
        false,
        false,
        "warn".to_owned(),
        7,
        3,
        3,
        None,
    ))
}

#[tokio::test]
async fn file_listener_never_exposes_application_routes() {
    use super::files_router;
    use axum::{
        Router,
        body::{Body, to_bytes},
        http::{Method, Request, StatusCode},
    };
    use tower::ServiceExt;

    let app: Router = files_router(test_state().await);
    for path in [
        "/",
        "/api/auth/me",
        "/api/auth/session",
        "/assets/css/styles.css",
        "/f",
        "/robots.txt",
        "/ws/demo/demo",
    ] {
        let response = app
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
        assert!(response.headers().get("content-type").is_none(), "{path}");
        assert!(
            to_bytes(response.into_body(), 256)
                .await
                .unwrap()
                .is_empty(),
            "{path}"
        );
    }

    for path in ["/health"] {
        for method in [Method::GET, Method::HEAD] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method.clone())
                        .uri(path)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK, "{method} {path}");
            let bytes = to_bytes(response.into_body(), 256).await.unwrap();
            if method == Method::GET {
                assert_eq!(bytes.as_ref(), b"ok", "{path}");
            } else {
                assert!(bytes.is_empty(), "{path}");
            }
        }
    }

    for method in [Method::GET, Method::HEAD] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method.clone())
                    .uri("/f/missing/photo.png")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{method}");
    }
    let response = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/f/missing/photo.png")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn application_file_routes_follow_the_selected_mode() {
    use super::router;
    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
    };
    use tower::ServiceExt;

    let state = test_state().await;
    for (serve_files, expected_content_type) in [(false, "text/html"), (true, "application/json")] {
        let app = router(
            state.clone(),
            "static",
            22 * 1024 * 1024,
            600,
            false,
            serve_files,
        );
        for path in ["/", "/health"] {
            let response = app
                .clone()
                .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK, "{path}");
        }
        let file = app
            .oneshot(
                Request::builder()
                    .uri("/f/missing/photo.png")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(file.status(), StatusCode::NOT_FOUND);
        assert!(
            file.headers()[header::CONTENT_TYPE]
                .to_str()
                .unwrap()
                .starts_with(expected_content_type)
        );
    }
}
