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
fn password_is_checked_against_its_hash() {
    let hash = hash_password("workspace-secret");
    assert!(password_matches(&hash, "workspace-secret"));
    assert!(!password_matches(&hash, "wrong"));
    assert!(!password_matches("", ""));
    assert!(!password_matches("not a hash", "not a hash"));
}

#[test]
fn cutoff_sorts_with_every_database_timestamp_layout() {
    let cutoff = timestamp_cutoff(1);
    let day = |days: i64, suffix: &str| {
        (Utc::now() - chrono::Duration::days(days))
            .format("%Y-%m-%d %H:%M:%S")
            .to_string()
            + suffix
    };
    for suffix in ["", ".123456+00"] {
        assert!(day(2, suffix) < cutoff);
        assert!(day(0, suffix) > cutoff);
    }
}
