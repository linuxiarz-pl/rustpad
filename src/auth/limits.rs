/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use std::time::Duration;

use axum::http::HeaderMap;

use super::{AuthError, ONE_HOUR, User, normalize};
use crate::state::SharedState;

/// Messages one mailbox may receive per hour, whoever causes them.
const MAIL_PER_RECIPIENT: u32 = 30;

/// Counts an attempt; `message` is completed with the remaining time.
pub(super) async fn check_limit(
    state: &SharedState,
    key: String,
    max_attempts: u32,
    window: Duration,
    message: &str,
) -> Result<(), AuthError> {
    state
        .check_rate_limit(key, max_attempts, window)
        .await
        .map_err(|seconds| AuthError::rate_limited(&format!("{message} {seconds} seconds.")))
}

/// Counts messages an account sends to other people.
pub(crate) async fn limit_mail(
    state: &SharedState,
    user_id: i64,
    messages: usize,
) -> Result<(), AuthError> {
    for _ in 0..messages {
        check_limit(
            state,
            format!("mail-sender:{user_id}"),
            state.settings.mail_limit_per_hour,
            ONE_HOUR,
            "Too many invitations or e-mails. Try again in",
        )
        .await?;
    }
    Ok(())
}

pub(crate) async fn limit_mail_recipient(
    state: &SharedState,
    email: &str,
) -> Result<(), AuthError> {
    check_limit(
        state,
        format!("mail-recipient:{}", normalize(email)),
        MAIL_PER_RECIPIENT,
        ONE_HOUR,
        "Too many e-mails were sent to this address. Try again in",
    )
    .await
}

/// Counts new notes and workspaces per account, or per address for guests.
pub(crate) async fn limit_creation(
    state: &SharedState,
    headers: &HeaderMap,
    user: Option<&User>,
) -> Result<(), AuthError> {
    let limit = state.settings.create_limit_per_hour;
    let (key, limit) = match user {
        Some(user) => (format!("create-user:{}", user.id), limit),
        None => {
            let client_key = crate::security::client_key(headers);
            let limit = crate::security::client_limit(&client_key, limit);
            (format!("create-client:{client_key}"), limit)
        }
    };
    check_limit(
        state,
        key,
        limit,
        ONE_HOUR,
        "Too many notes or workspaces were created. Try again in",
    )
    .await
}

fn registration_key(client_key: &str) -> String {
    format!("register-client:{client_key}")
}

/// Counts a registration or a nickname lookup, both of which tell whether a
/// nickname is registered.
pub(super) async fn limit_registration(
    state: &SharedState,
    client_key: &str,
) -> Result<(), AuthError> {
    let limit = state.settings.registration_limit_per_hour;
    if limit == 0 {
        return Ok(());
    }
    check_limit(
        state,
        registration_key(client_key),
        crate::security::client_limit(client_key, limit),
        ONE_HOUR,
        "Too many registration attempts. Try again in",
    )
    .await
}

/// Takes back a lookup that did not find anybody else's account.
pub(super) async fn refund_registration(state: &SharedState, client_key: &str) {
    state.refund_rate_limit(&registration_key(client_key)).await;
}
