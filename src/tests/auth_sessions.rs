/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use super::*;

#[test]
fn sessions_are_extended_only_up_to_the_maximum_age() {
    let now = DateTime::parse_from_rfc3339("2027-01-31T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    let expiry = |created| extended_expiry(created, now, 3, 30);
    // SQLite/MySQL and PostgreSQL text formats.
    assert_eq!(expiry("2027-01-30 12:00:00"), Some(now + Duration::days(3)));
    assert_eq!(
        expiry("2027-01-02 12:00:00.123456+00").map(|value| value.date_naive().to_string()),
        Some("2027-02-01".into())
    );
    // Existing old sessions are not cut off, only no longer extended.
    assert_eq!(expiry("2026-10-01 12:00:00"), None);
}

#[test]
fn stored_session_value_is_not_a_usable_token() {
    let stored = session_token_key("cookie-token");
    assert!(stored.starts_with(HASHED_PREFIX));
    assert_ne!(session_token_key(&stored), stored);
}
