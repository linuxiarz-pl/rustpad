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
fn normalizes_bare_domain_and_http_origins() {
    assert_eq!(
        normalize_public_base(Some("files.note.example.com".into())).unwrap(),
        Some("https://files.note.example.com".into())
    );
    assert_eq!(
        normalize_public_base(Some("http://localhost:3001/".into())).unwrap(),
        Some("http://localhost:3001".into())
    );
    assert_eq!(normalize_public_base(Some("  ".into())).unwrap(), None);
}

#[test]
fn rejects_non_origin_public_urls() {
    assert!(normalize_public_base(Some("ftp://files.example.com".into())).is_err());
    assert!(normalize_public_base(Some("https://files.example.com/path".into())).is_err());
    assert!(normalize_public_base(Some("https://user@files.example.com".into())).is_err());
    assert!(normalize_public_base(Some("files.example.com\\path".into())).is_err());
}

#[test]
fn extracts_canonical_path_from_relative_and_absolute_urls() {
    assert_eq!(
        canonical_file_path("/f/token/image.png"),
        Some("/f/token/image.png".into())
    );
    assert_eq!(
        canonical_file_path("https://files.example.com/f/token/image.png"),
        Some("/f/token/image.png".into())
    );
    assert_eq!(
        canonical_file_path("https://files.example.com/f/token/image.png?download=1"),
        Some("/f/token/image.png".into())
    );
    assert_eq!(canonical_file_path("/files/token/image.png"), None);
}

#[test]
fn switches_between_custom_origin_and_application_path() {
    let stored = "/f/token/manual.pdf";
    assert_eq!(public_file_url(None, stored), stored);
    assert_eq!(
        public_file_url(Some("https://files.example.com"), stored),
        "https://files.example.com/f/token/manual.pdf"
    );
    assert_eq!(
        public_file_url(None, "https://old.example.com/f/token/manual.pdf"),
        stored
    );
    assert_eq!(
        public_file_url(Some("https://files.example.com"), "/invalid/path"),
        "/invalid/path"
    );
}
