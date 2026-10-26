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
