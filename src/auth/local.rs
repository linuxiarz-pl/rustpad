/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use tracing::{debug, info, warn};

use crate::state::SharedState;

use super::{
    AuthError, SessionResponse, create_session, email_domain, find_user_by_email, validate_email,
    verify_password,
};

pub(super) async fn login(
    state: &SharedState,
    login: &str,
    password: &str,
) -> Result<SessionResponse, AuthError> {
    let email = validate_email(login)?;
    debug!(email_domain = %email_domain(&email), "login requested");
    let user = find_user_by_email(state, &email)
        .await?
        .ok_or_else(|| AuthError::unauthorized("Invalid e-mail address or password."))?;
    if user.is_active == 0 {
        warn!(user_id = user.id, "login rejected: inactive account");
        return Err(AuthError::forbidden("This account is inactive."));
    }
    if !verify_password(&user.password_hash, password) {
        warn!(user_id = user.id, "login rejected: invalid password");
        return Err(AuthError::unauthorized(
            "Invalid e-mail address or password.",
        ));
    }
    if state.account_confirmation_required && user.confirmed_at.is_none() {
        return Err(AuthError::forbidden(
            "Confirm the account using the link sent by e-mail before logging in.",
        ));
    }
    let session = create_session(state, &user).await?;
    info!(user_id = user.id, nickname = %user.nickname, "login successful");
    Ok(session)
}
