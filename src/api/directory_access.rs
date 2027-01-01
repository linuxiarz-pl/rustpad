/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

//! With a directory (LDAP/AD) as the only account source, guests may open public
//! pages and use share links, but creating and changing content needs an account.

use axum::{extract::Request, http::Method, middleware::Next};

use super::*;

#[derive(Debug, PartialEq, Eq)]
enum Change<'a> {
    Create,
    Resource { kind: &'static str, slug: &'a str },
}

/// The content an API request would change, or None when it only reads.
fn requested_change<'a>(method: &Method, path: &'a str) -> Option<Change<'a>> {
    if matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) {
        return None;
    }
    let mut segments = path.strip_prefix("/api/")?.trim_end_matches('/').split('/');
    let kind = match segments.next()? {
        "pads" => "pad",
        "workspaces" => "workspace",
        _ => return None,
    };
    let Some(slug) = segments.next() else {
        return Some(Change::Create);
    };
    // These endpoints use POST/PUT only to carry a password in the body.
    let reads = match segments.next_back() {
        Some("open" | "history") => *method == Method::POST,
        Some("files") => *method == Method::PUT,
        _ => false,
    };
    (!reads).then_some(Change::Resource { kind, slug })
}

pub(crate) async fn guest_write_denied(
    state: &SharedState,
    headers: &HeaderMap,
    kind: &str,
    slug: &str,
) -> Result<bool, ApiError> {
    if state.ldap.is_none() || session_user(state, headers).await?.is_some() {
        return Ok(false);
    }
    for token in [
        crate::security::share_session_token(headers, kind, slug),
        crate::security::bearer_token(headers),
    ] {
        let permission = crate::auth::share_access_permission(state, kind, slug, token)
            .await
            .map_err(|error| ApiError::forbidden(&error.message))?;
        if permission.as_deref() == Some("rw") {
            return Ok(false);
        }
    }
    Ok(true)
}

pub async fn require_directory_account(
    State(state): State<SharedState>,
    request: Request,
    next: Next,
) -> Response {
    if state.ldap.is_some()
        && let Some(change) = requested_change(request.method(), request.uri().path())
    {
        let headers = request.headers();
        let denied = match change {
            Change::Create => session_user(&state, headers)
                .await
                .map(|user| user.is_none()),
            Change::Resource { kind, slug } => {
                guest_write_denied(&state, headers, kind, slug).await
            }
        };
        match denied {
            Ok(false) => {}
            Ok(true) => {
                return ApiError::forbidden("Log in with your organization account to do this.")
                    .into_response();
            }
            Err(error) => return error.into_response(),
        }
    }
    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_changes_from_reads() {
        let change = |method: Method, path| requested_change(&method, path);
        assert_eq!(change(Method::POST, "/api/pads"), Some(Change::Create));
        assert_eq!(
            change(Method::POST, "/api/workspaces"),
            Some(Change::Create)
        );
        let workspace = || {
            Some(Change::Resource {
                kind: "workspace",
                slug: "team",
            })
        };
        assert_eq!(
            change(Method::POST, "/api/workspaces/team/notes"),
            workspace()
        );
        for path in [
            "/api/workspaces/team/notes/plan",
            "/api/workspaces/team/notes/plan/files/3",
            "/api/workspaces/team/notes/open",
        ] {
            assert_eq!(change(Method::DELETE, path), workspace(), "{path}");
        }
        assert_eq!(
            change(Method::POST, "/api/workspaces/team/notes/plan/files"),
            workspace()
        );
        for (method, path) in [
            (Method::GET, "/api/workspaces/team"),
            (Method::POST, "/api/workspaces/team/open"),
            (Method::POST, "/api/pads/plan/history"),
            (Method::PUT, "/api/pads/plan/files"),
            (Method::POST, "/api/auth/login"),
            (Method::POST, "/api/public/token/tasks"),
        ] {
            assert_eq!(change(method, path), None, "{path}");
        }
    }
}
