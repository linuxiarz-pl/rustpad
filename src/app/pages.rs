/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use axum::{
    extract::{OriginalUri, Path, RawQuery, State},
    http::{HeaderMap, HeaderValue, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};

use crate::{assets, auth, db, state::SharedState};

fn decode_query_component(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' if index + 2 < bytes.len() => {
                let high = (bytes[index + 1] as char).to_digit(16)? as u8;
                let low = (bytes[index + 2] as char).to_digit(16)? as u8;
                decoded.push((high << 4) | low);
                index += 3;
            }
            b'%' => return None,
            b'+' => {
                decoded.push(b' ');
                index += 1;
            }
            byte => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(decoded).ok()
}

fn share_token_from_query(query: Option<&str>) -> (bool, Option<String>) {
    let Some(query) = query else {
        return (false, None);
    };
    for field in query.split('&') {
        let (name, value) = field.split_once('=').unwrap_or((field, ""));
        if decode_query_component(name).as_deref() == Some("share") {
            return (true, decode_query_component(value));
        }
    }
    (false, None)
}

fn canonical_resource_url(uri: &Uri) -> String {
    let remaining_query = uri.query().map(|query| {
        query
            .split('&')
            .filter(|field| {
                let name = field.split_once('=').map_or(*field, |(name, _)| name);
                decode_query_component(name).as_deref() != Some("share")
            })
            .collect::<Vec<_>>()
            .join("&")
    });
    match remaining_query.as_deref().filter(|query| !query.is_empty()) {
        Some(query) => format!("{}?{query}", uri.path()),
        None => uri.path().to_owned(),
    }
}

async fn share_session_redirect(
    state: &SharedState,
    headers: &HeaderMap,
    uri: &Uri,
    kind: &str,
    slug: &str,
    share: Option<&str>,
) -> Response {
    let client_key = crate::security::client_key(headers);
    let cookie = match share.map(str::trim).filter(|value| !value.is_empty()) {
        Some(share) => {
            match auth::create_share_session(state, kind, slug, share, &client_key).await {
                Ok(Some(session)) => Some(crate::security::share_session_cookie(
                    kind,
                    slug,
                    &session.token,
                    session.max_age_seconds,
                )),
                Ok(None) => None,
                Err(error) => {
                    tracing::warn!(error = %error.message, kind, slug, "failed to exchange share link for guest session");
                    None
                }
            }
        }
        None => None,
    };

    let mut response = StatusCode::SEE_OTHER.into_response();
    response.headers_mut().insert(
        header::LOCATION,
        HeaderValue::from_str(&canonical_resource_url(uri))
            .expect("request URI is a valid redirect location"),
    );
    if let Some(cookie) = cookie {
        response.headers_mut().insert(header::SET_COOKIE, cookie);
    }
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, max-age=0"),
    );
    response
        .headers_mut()
        .insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    response
}

/// The page shell is served before access is verified, so it may contain the
/// title only when anyone can open the resource.
fn title_is_public(is_private: i64, password_hash: Option<&str>) -> bool {
    is_private == 0 && password_hash.is_none()
}

#[allow(clippy::too_many_arguments)]
fn render_editor_page(
    state: &SharedState,
    entrypoint: &str,
    resource_kind: &str,
    document_title: &str,
    document_title_i18n: Option<&str>,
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
        .replace(
            "__DOCUMENT_TITLE_I18N__",
            document_title_i18n
                .map(|key| format!(r#"data-i18n="{}""#, escape_html(key)))
                .as_deref()
                .unwrap_or(""),
        )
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
    let mut response = "User-agent: *\nDisallow: /f/\n".into_response();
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

pub(super) async fn pad(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    RawQuery(query): RawQuery,
    OriginalUri(uri): OriginalUri,
) -> Response {
    match db::find_pad(&state.db, &slug).await {
        Ok(Some(pad)) => {
            let (has_share, share) = share_token_from_query(query.as_deref());
            if has_share {
                return share_session_redirect(
                    &state,
                    &headers,
                    &uri,
                    "pad",
                    &slug,
                    share.as_deref(),
                )
                .await;
            }
            let show_title = title_is_public(pad.is_private, pad.password_hash.as_deref());
            render_editor_page(
                &state,
                "pad",
                "pad",
                if show_title { &pad.title } else { "Note" },
                if show_title {
                    None
                } else {
                    Some("common.note")
                },
                "RustPad",
                "/",
                "home-brand",
                "note",
                "<kbd>Alt+Enter</kbd><span>New line while editing Preview</span><kbd>Esc</kbd><span>Edit raw Markdown of current Preview line</span>",
            )
        }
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
    headers: HeaderMap,
    Path(workspace_slug): Path<String>,
    RawQuery(query): RawQuery,
    OriginalUri(uri): OriginalUri,
) -> Response {
    match db::find_workspace(&state.db, &workspace_slug).await {
        Ok(Some(workspace)) => {
            let (has_share, share) = share_token_from_query(query.as_deref());
            if has_share {
                return share_session_redirect(
                    &state,
                    &headers,
                    &uri,
                    "workspace",
                    &workspace_slug,
                    share.as_deref(),
                )
                .await;
            }
            let show_title =
                title_is_public(workspace.is_private, workspace.password_hash.as_deref());
            let html = include_str!("../../static/workspace.html")
                .replace(
                    "__WORKSPACE_TITLE__",
                    &escape_html(if show_title {
                        &workspace.title
                    } else {
                        "Workspace"
                    }),
                )
                .replace(
                    "__WORKSPACE_TITLE_I18N__",
                    if show_title {
                        ""
                    } else {
                        r#"data-i18n="common.workspace""#
                    },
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
    headers: HeaderMap,
    Path((workspace_slug, note_slug)): Path<(String, String)>,
    RawQuery(query): RawQuery,
    OriginalUri(uri): OriginalUri,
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
        Ok(Some(note)) => {
            let (has_share, share) = share_token_from_query(query.as_deref());
            if has_share {
                return share_session_redirect(
                    &state,
                    &headers,
                    &uri,
                    "workspace",
                    &workspace_slug,
                    share.as_deref(),
                )
                .await;
            }
            let show_title =
                title_is_public(workspace.is_private, workspace.password_hash.as_deref());
            render_editor_page(
                &state,
                "note",
                "note",
                if show_title { &note.title } else { "Note" },
                if show_title {
                    None
                } else {
                    Some("common.note")
                },
                if show_title {
                    &workspace.title
                } else {
                    "Workspace"
                },
                &format!("/w/{workspace_slug}"),
                "",
                "workspace",
                "",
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
        .replace(
            "__APP_THEME_BOOTSTRAP__",
            &format!(
                "{}{}",
                assets::theme_bootstrap(),
                assets::language_bootstrap()
            ),
        )
        .replace(
            "__APP_STYLESHEET__",
            &assets::stylesheet_tag(asset_version, "styles"),
        )
        .replace("__APP_IMPORT_MAP__", &assets::import_map_tag(asset_version))
        .replace("__APP_I18N__", assets::i18n_entrypoint())
        .replace("__ERROR_CODE__", &escape_html(code))
        .replace("__ERROR_TITLE__", &escape_html(title))
        .replace("__ERROR_MESSAGE__", &escape_html(message))
        .replace("__PRIMARY_URL__", &escape_html(primary_url))
        .replace("__PRIMARY_LABEL__", &escape_html(primary_label));

    let mut response = (status, assets::html_response(html)).into_response();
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
        // A title must not be taken for a template placeholder.
        .replace("__", "&#95;&#95;")
}

#[cfg(test)]
#[path = "../tests/app_pages.rs"]
mod tests;
