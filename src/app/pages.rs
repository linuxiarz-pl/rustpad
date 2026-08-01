/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use axum::{
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Response},
};

use crate::{assets, db, state::SharedState};

fn render_editor_page(
    state: &SharedState,
    entrypoint: &str,
    resource_kind: &str,
    document_title: &str,
    parent_title: &str,
    parent_url: &str,
    parent_class: &str,
    protected_resource_label: &str,
    extra_shortcuts: &str,
) -> Response {
    let (resource_aria_label, resource_breadcrumb) = if resource_kind == "note" {
        (
            "RustPad Workspace Note",
            format!(
                r#"<a id="resource-parent-link" class="resource-brand__kind" href="{}">Workspace</a><span class="resource-brand__separator" aria-hidden="true">/</span><span class="resource-brand__kind resource-brand__kind--current" aria-current="page">Note</span>"#,
                escape_html(parent_url)
            ),
        )
    } else {
        (
            "RustPad Note",
            r#"<span class="resource-brand__kind resource-brand__kind--current" aria-current="page">Note</span>"#.to_string(),
        )
    };

    let html = include_str!("../../static/editor.html")
        .replace("__RESOURCE_KIND__", resource_kind)
        .replace("__RESOURCE_ARIA_LABEL__", resource_aria_label)
        .replace("__RESOURCE_BREADCRUMB__", &resource_breadcrumb)
        .replace("__DOCUMENT_TITLE__", &escape_html(document_title))
        .replace("__PARENT_TITLE__", &escape_html(parent_title))
        .replace("__PARENT_URL__", &escape_html(parent_url))
        .replace("__PARENT_CLASS__", parent_class)
        .replace("__PROTECTED_RESOURCE_LABEL__", protected_resource_label)
        .replace("__EXTRA_SHORTCUTS__", extra_shortcuts);
    assets::render_html(
        &html,
        &state.asset_version,
        state.registration_enabled,
        state.ldap.is_some(),
        &state.frontend_log_level,
        state.upload_max_size_bytes,
        entrypoint,
    )
}

pub(super) async fn health() -> &'static str {
    "ok"
}

pub(super) async fn favicon() -> Response {
    static FAVICON: &[u8] = include_bytes!("../../static/icons/favicon.ico");
    (
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("image/x-icon"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=604800, must-revalidate"),
            ),
        ],
        FAVICON,
    )
        .into_response()
}

pub(super) async fn favicon_svg() -> Response {
    static FAVICON: &str = include_str!("../../static/icons/favicon.svg");
    (
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("image/svg+xml; charset=utf-8"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=604800, must-revalidate"),
            ),
        ],
        FAVICON,
    )
        .into_response()
}

pub(super) async fn favicon_png() -> Response {
    static FAVICON: &[u8] = include_bytes!("../../static/icons/favicon-32.png");
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("image/png")),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=604800, must-revalidate"),
            ),
        ],
        FAVICON,
    )
        .into_response()
}

pub(super) async fn apple_touch_icon() -> Response {
    static ICON: &[u8] = include_bytes!("../../static/icons/apple-touch-icon.png");
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("image/png")),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=604800, must-revalidate"),
            ),
        ],
        ICON,
    )
        .into_response()
}

pub(super) async fn robots_txt() -> Response {
    let mut response = "User-agent: *\nDisallow: /f/\nDisallow: /files/\n".into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
}

pub(super) async fn home(State(state): State<SharedState>) -> Response {
    assets::render_html(
        include_str!("../../static/home.html"),
        &state.asset_version,
        state.registration_enabled,
        state.ldap.is_some(),
        &state.frontend_log_level,
        state.upload_max_size_bytes,
        "home",
    )
}

pub(super) async fn pad(State(state): State<SharedState>, Path(slug): Path<String>) -> Response {
    match db::find_pad(&state.db, &slug).await {
        Ok(Some(pad)) => render_editor_page(
            &state,
            "pad",
            "pad",
            &pad.title,
            "RustPad",
            "/",
            "home-brand",
            "note",
            "<kbd>Alt+Enter</kbd><span>New line while editing Preview</span><kbd>Esc</kbd><span>Edit raw Markdown of current Preview line</span>",
        ),
        Ok(None) => error_response(
            StatusCode::NOT_FOUND,
            "404",
            "Note not found",
            "This note does not exist or has been deleted.",
            "/",
            "Home page",
            &state.asset_version,
        ),
        Err(error) => {
            tracing::error!(%error, %slug, "failed to load standalone pad");
            internal_error(&state.asset_version)
        }
    }
}

pub(super) async fn public_page(
    State(state): State<SharedState>,
    Path(token): Path<String>,
) -> Response {
    match db::find_published_page(&state.db, &token).await {
        Ok(Some(_)) => assets::render_html(
            include_str!("../../static/public.html"),
            &state.asset_version,
            state.registration_enabled,
            state.ldap.is_some(),
            &state.frontend_log_level,
            state.upload_max_size_bytes,
            "public",
        ),
        Ok(None) => error_response(
            StatusCode::NOT_FOUND,
            "404",
            "Published page not found",
            "The link is invalid or the published page has been removed.",
            "/",
            "Home page",
            &state.asset_version,
        ),
        Err(error) => {
            tracing::error!(%error, %token, "failed to load published page");
            internal_error(&state.asset_version)
        }
    }
}

pub(super) async fn workspace(
    State(state): State<SharedState>,
    Path(workspace_slug): Path<String>,
) -> Response {
    match db::find_workspace(&state.db, &workspace_slug).await {
        Ok(Some(workspace)) => {
            let html = include_str!("../../static/workspace.html").replace(
                "__WORKSPACE_TITLE__",
                &escape_html(if workspace.is_private != 0 {
                    "Workspace"
                } else {
                    &workspace.title
                }),
            );
            assets::render_html(
                &html,
                &state.asset_version,
                state.registration_enabled,
                state.ldap.is_some(),
                &state.frontend_log_level,
                state.upload_max_size_bytes,
                "workspace",
            )
        }
        Ok(None) => error_response(
            StatusCode::NOT_FOUND,
            "404",
            "Page not found",
            "Check the address or return to the home page.",
            "/",
            "Home page",
            &state.asset_version,
        ),
        Err(error) => {
            tracing::error!(%error, %workspace_slug, "failed to load workspace page");
            internal_error(&state.asset_version)
        }
    }
}

pub(super) async fn note(
    State(state): State<SharedState>,
    Path((workspace_slug, note_slug)): Path<(String, String)>,
) -> Response {
    let workspace = match db::find_workspace(&state.db, &workspace_slug).await {
        Ok(Some(workspace)) => workspace,
        Ok(None) => {
            return error_response(
                StatusCode::NOT_FOUND,
                "404",
                "Page not found",
                "Check the address or return to the home page.",
                "/",
                "Home page",
                &state.asset_version,
            );
        }
        Err(error) => {
            tracing::error!(%error, %workspace_slug, "failed to load note workspace");
            return internal_error(&state.asset_version);
        }
    };

    match db::find_note(&state.db, workspace.id, &note_slug).await {
        Ok(Some(note)) => render_editor_page(
            &state,
            "note",
            "note",
            if workspace.is_private != 0 {
                "Note"
            } else {
                &note.title
            },
            if workspace.is_private != 0 {
                "Workspace"
            } else {
                &workspace.title
            },
            &format!("/w/{workspace_slug}"),
            "",
            "workspace",
            "",
        ),
        Ok(None) => error_response(
            StatusCode::NOT_FOUND,
            "404",
            "Page not found",
            "Check the address or return to the home page.",
            "/",
            "Home page",
            &state.asset_version,
        ),
        Err(error) => {
            tracing::error!(%error, %workspace_slug, %note_slug, "failed to load note page");
            internal_error(&state.asset_version)
        }
    }
}

pub(super) async fn static_not_found(State(state): State<SharedState>) -> Response {
    error_response(
        StatusCode::NOT_FOUND,
        "404",
        "File not found",
        "The requested static file does not exist.",
        "/",
        "Home page",
        &state.asset_version,
    )
}

pub(super) async fn method_not_allowed(State(state): State<SharedState>) -> Response {
    error_response(
        StatusCode::METHOD_NOT_ALLOWED,
        "405",
        "Method not allowed",
        "This address does not support the requested operation.",
        "/",
        "Home page",
        &state.asset_version,
    )
}

pub(super) async fn not_found(State(state): State<SharedState>) -> Response {
    error_response(
        StatusCode::NOT_FOUND,
        "404",
        "Page not found",
        "Check the address or return to the home page.",
        "/",
        "Home page",
        &state.asset_version,
    )
}

fn internal_error(asset_version: &str) -> Response {
    error_response(
        StatusCode::INTERNAL_SERVER_ERROR,
        "500",
        "Server error",
        "The page could not be loaded. Please try again shortly.",
        "/",
        "Home page",
        asset_version,
    )
}

pub(super) fn error_response(
    status: StatusCode,
    code: &str,
    title: &str,
    message: &str,
    primary_url: &str,
    primary_label: &str,
    asset_version: &str,
) -> Response {
    let html = include_str!("../../static/error.html")
        .replace("__APP_THEME_BOOTSTRAP__", assets::theme_bootstrap())
        .replace(
            "__APP_STYLESHEET__",
            &assets::stylesheet_tag(asset_version, "styles"),
        )
        .replace("__ERROR_CODE__", &escape_html(code))
        .replace("__ERROR_TITLE__", &escape_html(title))
        .replace("__ERROR_MESSAGE__", &escape_html(message))
        .replace("__PRIMARY_URL__", &escape_html(primary_url))
        .replace("__PRIMARY_LABEL__", &escape_html(primary_label));

    let mut response = (status, Html(html)).into_response();
    no_store(&mut response);
    response
}

fn no_store(response: &mut Response) {
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
