/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use super::{megabytes_to_bytes, multipart_body_limit_bytes, parse_files_port};

#[test]
fn converts_upload_megabytes_to_bytes() {
    assert_eq!(megabytes_to_bytes("LIMIT", 5).unwrap(), 5 * 1024 * 1024);
}

#[test]
fn rejects_overflowing_upload_limit() {
    assert!(megabytes_to_bytes("LIMIT", u64::MAX).is_err());
}

#[test]
fn multipart_limit_uses_user_limit_when_guest_uploads_are_disabled() {
    assert_eq!(
        multipart_body_limit_bytes(20 * 1024 * 1024, false, 50 * 1024 * 1024),
        21 * 1024 * 1024
    );
}

#[test]
fn multipart_limit_uses_larger_enabled_guest_limit() {
    assert_eq!(
        multipart_body_limit_bytes(20 * 1024 * 1024, true, 50 * 1024 * 1024),
        51 * 1024 * 1024
    );
}

#[test]
fn dedicated_file_port_defaults_to_3001_and_can_be_overridden() {
    assert_eq!(parse_files_port("3001", 3000).unwrap(), 3001);
    assert_eq!(parse_files_port("8081", 8080).unwrap(), 8081);
}

#[test]
fn dedicated_file_port_must_not_conflict_with_the_application() {
    assert!(parse_files_port("3000", 3000).is_err());
    assert!(parse_files_port("0", 3000).is_err());
    assert!(parse_files_port("65536", 3000).is_err());
    assert!(parse_files_port("not-a-port", 3000).is_err());
}

fn limits_from(content: &str) -> Result<crate::state::SecuritySettings, String> {
    let path = std::env::temp_dir().join(format!(
        "rustpad-config-{}.yaml",
        crate::db::random_suffix(8)
    ));
    std::fs::write(&path, content).unwrap();
    let values = super::ConfigValues::load(Some(&path));
    std::fs::remove_file(&path).unwrap();
    super::load_security_settings(&values.unwrap()).map_err(|error| error.to_string())
}

#[test]
fn storage_and_registration_limits_are_configurable() {
    const MEGABYTE: i64 = 1024 * 1024;
    let defaults = limits_from("").unwrap();
    assert_eq!(defaults.storage.account, 1024 * MEGABYTE);
    assert_eq!(defaults.storage.unowned, 1024 * MEGABYTE);
    assert_eq!(defaults.guest_upload_bytes_per_day, 100 * MEGABYTE as u64);
    assert_eq!(defaults.registration_limit_per_hour, 30);

    let changed = limits_from(
        "account_storage_limit_mb: 5\nunowned_storage_limit_mb: 6\n\
         guest_upload_limit_mb_per_day: 7\nregistration_limit_per_hour: 0\n",
    )
    .unwrap();
    assert_eq!(changed.storage.account, 5 * MEGABYTE);
    assert_eq!(changed.storage.unowned, 6 * MEGABYTE);
    assert_eq!(changed.guest_upload_bytes_per_day, 7 * MEGABYTE as u64);
    assert_eq!(changed.registration_limit_per_hour, 0);
}

#[test]
fn invalid_limits_are_errors_that_name_the_variable() {
    for name in [
        "ACCOUNT_STORAGE_LIMIT_MB",
        "UNOWNED_STORAGE_LIMIT_MB",
        "GUEST_UPLOAD_LIMIT_MB_PER_DAY",
        "REGISTRATION_LIMIT_PER_HOUR",
    ] {
        for value in ["1GB", "-1", "1.5", "99999999999999999"] {
            let error = limits_from(&format!("{}: {value}", name.to_lowercase())).unwrap_err();
            assert!(error.contains(name), "{name}={value}: {error}");
        }
    }
}

#[test]
fn exempt_addresses_are_validated() {
    assert!(limits_from("limit_exempt_addresses: \"\"\n").is_ok());
    assert!(limits_from("limit_exempt_addresses: 203.0.113.10,2001:db8::/48\n").is_ok());
    for invalid in [
        "office.example",
        "203.0.113.0/33",
        "203.0.113.10;203.0.113.11",
    ] {
        let error = limits_from(&format!("limit_exempt_addresses: {invalid}\n"))
            .err()
            .unwrap();
        assert!(error.contains("LIMIT_EXEMPT_ADDRESSES"), "{error}");
        assert!(error.contains(invalid), "{error}");
    }
}
