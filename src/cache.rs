/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

pub const DISABLED_CACHE_CONTROL: &str = "no-cache, no-store, must-revalidate";

pub fn cache_control(max_age_seconds: u64) -> String {
    if max_age_seconds == 0 {
        DISABLED_CACHE_CONTROL.into()
    } else {
        format!("public, max-age={max_age_seconds}")
    }
}
