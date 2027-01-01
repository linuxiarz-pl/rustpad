/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use super::*;

fn websocket_headers(origin: &'static str, host: &'static str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(header::ORIGIN, HeaderValue::from_static(origin));
    headers.insert(header::HOST, HeaderValue::from_static(host));
    headers
}

#[test]
fn account_sessions_are_cookie_only() {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::AUTHORIZATION,
        HeaderValue::from_static("Bearer legacy-account-token"),
    );
    assert_eq!(session_token(&headers), None);
    assert_eq!(bearer_token(&headers), Some("legacy-account-token"));

    headers.insert(
        header::COOKIE,
        HeaderValue::from_static("__Host-rustpad_session=cookie-token"),
    );
    assert_eq!(session_token(&headers), Some("cookie-token"));
}

fn resolved(settings: &ProxySettings, peer: &str, forwarded: &[(&'static str, &str)]) -> String {
    let mut headers = HeaderMap::new();
    // A client must not be able to choose its own key.
    headers.insert(CLIENT_KEY_HEADER, HeaderValue::from_static("ip:spoofed"));
    for (name, value) in forwarded {
        headers.append(*name, HeaderValue::from_str(value).unwrap());
    }
    resolve_client_address(settings, Some(peer.parse().unwrap()), &mut headers);
    client_key(&headers)
}

#[test]
fn direct_clients_cannot_choose_their_address() {
    let settings = ProxySettings::default();
    for header in ["x-forwarded-for", "x-real-ip", "cf-connecting-ip"] {
        assert_eq!(
            resolved(&settings, "203.0.113.7", &[(header, "198.51.100.1")]),
            "ip:203.0.113.7"
        );
    }
}

#[test]
fn forwarded_addresses_are_read_from_the_right() {
    let settings = ProxySettings::default();
    assert_eq!(
        resolved(
            &settings,
            "172.18.0.2",
            &[("x-forwarded-for", "1.1.1.1, 198.51.100.9, 10.0.0.4")]
        ),
        "ip:198.51.100.9"
    );
    // Repeated headers are one list.
    assert_eq!(
        resolved(
            &settings,
            "127.0.0.1",
            &[
                ("x-forwarded-for", "1.1.1.1"),
                ("x-forwarded-for", "198.51.100.9")
            ]
        ),
        "ip:198.51.100.9"
    );
    assert_eq!(
        resolved(
            &settings,
            "::ffff:127.0.0.1",
            &[("x-real-ip", "198.51.100.9")]
        ),
        "ip:198.51.100.9"
    );
    assert_eq!(
        resolved(
            &settings,
            "172.18.0.2",
            &[("x-forwarded-for", "192.168.1.5")]
        ),
        "ip:192.168.1.5"
    );
    assert_eq!(
        resolved(
            &settings,
            "127.0.0.1",
            &[("x-forwarded-for", "2001:db8:1:2:aaaa::5")]
        ),
        "ip:2001:db8:1:2::/64"
    );
}

#[test]
fn cloudflare_header_requires_explicit_configuration() {
    let spoofed = [
        ("cf-connecting-ip", "1.1.1.1"),
        ("x-forwarded-for", "198.51.100.9"),
    ];
    assert_eq!(
        resolved(&ProxySettings::default(), "127.0.0.1", &spoofed),
        "ip:198.51.100.9"
    );
    let cloudflare = ProxySettings::parse("private", "cf-connecting-ip").unwrap();
    assert_eq!(resolved(&cloudflare, "127.0.0.1", &spoofed), "ip:1.1.1.1");
}

#[test]
fn explicit_proxy_list_replaces_private_networks() {
    let settings = ProxySettings::parse("10.0.0.0/8, 192.0.2.4", "auto").unwrap();
    let forwarded = [("x-forwarded-for", "1.1.1.1, 192.168.1.5")];
    assert_eq!(
        resolved(&settings, "192.0.2.4", &forwarded),
        "ip:192.168.1.5"
    );
    assert_eq!(
        resolved(&settings, "172.18.0.2", &forwarded),
        "ip:172.18.0.2"
    );

    let none = ProxySettings::parse("none", "auto").unwrap();
    assert_eq!(resolved(&none, "127.0.0.1", &forwarded), "ip:127.0.0.1");

    for invalid in ["10.0.0.0/33", "proxy.example", "10.0.0.1/", ""] {
        assert!(ProxySettings::parse(invalid, "auto").is_err(), "{invalid}");
    }
    assert!(ProxySettings::parse("private", "x-client-ip").is_err());
}

#[test]
fn proxy_without_client_addresses_gets_higher_limits() {
    let settings = ProxySettings::default();
    let shared = resolved(&settings, "172.18.0.2", &[]);
    assert_eq!(shared, "proxy:172.18.0.2");
    assert_eq!(client_limit(&shared, 30), 300);
    assert_eq!(client_limit("ip:198.51.100.9", 30), 30);
}

#[test]
fn https_is_recognised_only_from_trusted_proxies() {
    let settings = ProxySettings::default();
    let https = |peer: &str| {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
        resolve_client_address(&settings, Some(peer.parse().unwrap()), &mut headers).https
    };
    assert!(https("127.0.0.1"));
    assert!(!https("203.0.113.7"));
}

#[test]
fn accepts_same_origin_websocket() {
    let headers = websocket_headers("https://pad.example.com", "pad.example.com");
    assert!(websocket_origin_allowed(&headers));
}

#[test]
fn rejects_cross_origin_websocket() {
    let headers = websocket_headers("https://evil.example", "pad.example.com");
    assert!(!websocket_origin_allowed(&headers));
}

#[test]
fn does_not_trust_forwarded_host_for_websocket_origin() {
    let mut headers = websocket_headers("https://evil.example", "pad.example.com");
    headers.insert(
        axum::http::HeaderName::from_static("x-forwarded-host"),
        HeaderValue::from_static("evil.example"),
    );
    assert!(!websocket_origin_allowed(&headers));
}

#[test]
fn rejects_origin_with_path() {
    let headers = websocket_headers("https://pad.example.com/other", "pad.example.com");
    assert!(!websocket_origin_allowed(&headers));
}

#[test]
fn rejects_missing_websocket_origin() {
    let mut headers = HeaderMap::new();
    headers.insert(header::HOST, HeaderValue::from_static("pad.example.com"));
    assert!(!websocket_origin_allowed(&headers));
}

#[test]
fn secure_cookies_are_not_script_readable() {
    let cookie = session_cookie("abc123", 7);
    let value = cookie.to_str().unwrap();
    assert!(value.contains("HttpOnly"));
    assert!(value.contains("Secure"));
    assert!(value.contains("SameSite=Lax"));
    assert!(value.starts_with("__Host-rustpad_session=abc123;"));
}

#[test]
fn share_sessions_use_separate_scoped_opaque_cookies() {
    let cookie = share_session_cookie("workspace", "private-space", "opaque", 600);
    let value = cookie.to_str().unwrap();
    assert!(value.starts_with("__Host-rustpad_share_"));
    assert!(value.contains("=opaque;"));
    assert!(value.contains("Max-Age=600"));
    assert!(value.contains("HttpOnly"));
    assert!(value.contains("Secure"));
    assert!(value.contains("SameSite=Lax"));
}

#[test]
fn logout_cookie_discovery_only_selects_password_access_cookies() {
    let valid_name = "__Host-rustpad_access_0123456789abcdef01234567";
    let valid_token = "a".repeat(64);
    let mut headers = HeaderMap::new();
    headers.insert(
        header::COOKIE,
        HeaderValue::from_str(&format!(
            "{SESSION_COOKIE}=session-token; {valid_name}={valid_token}; __Host-rustpad_share_0123456789abcdef01234567=share-token; __Host-rustpad_access_too-short={valid_token}"
        ))
        .unwrap(),
    );

    assert_eq!(
        resource_access_cookies(&headers),
        vec![(valid_name.to_string(), Some(valid_token))]
    );
}

#[test]
fn malformed_password_access_token_is_cleared_but_not_revoked() {
    let name = "__Host-rustpad_access_0123456789abcdef01234567";
    let mut headers = HeaderMap::new();
    headers.insert(
        header::COOKIE,
        HeaderValue::from_str(&format!("{name}=not-a-valid-token")).unwrap(),
    );

    assert_eq!(
        resource_access_cookies(&headers),
        vec![(name.to_string(), None)]
    );
    let cleared = clear_resource_access_cookie(name).unwrap();
    assert!(cleared.to_str().unwrap().starts_with(&format!("{name}=;")));
}

#[test]
fn csrf_requires_matching_cookie_and_header() {
    let token = "a".repeat(CSRF_TOKEN_BYTES * 2);
    let mut headers = HeaderMap::new();
    headers.insert(
        header::COOKIE,
        HeaderValue::from_str(&format!("{CSRF_COOKIE}={token}")).unwrap(),
    );
    headers.insert(
        axum::http::HeaderName::from_static(CSRF_HEADER),
        HeaderValue::from_str(&token).unwrap(),
    );
    assert!(csrf_request_is_valid(&headers));

    headers.insert(
        axum::http::HeaderName::from_static(CSRF_HEADER),
        HeaderValue::from_static(
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        ),
    );
    assert!(!csrf_request_is_valid(&headers));
}

#[test]
fn csrf_cookie_is_strict_and_script_readable() {
    let token = "a".repeat(CSRF_TOKEN_BYTES * 2);
    let cookie = csrf_cookie(&token);
    let value = cookie.to_str().unwrap();
    assert!(value.contains("Secure"));
    assert!(value.contains("SameSite=Strict"));
    assert!(!value.contains("HttpOnly"));
}

#[test]
fn html_lists_use_the_shared_attribute_safe_escape() {
    let shared = include_str!("../../static/js/security.js");
    for entity in ["&amp;", "&lt;", "&gt;", "&quot;", "&#039;"] {
        assert!(shared.contains(entity), "{entity}");
    }
    for source in [
        include_str!("../../static/js/home.js"),
        include_str!("../../static/js/workspace.js"),
    ] {
        assert!(source.contains("import { escapeHtml, "));
        assert!(!source.contains("function escapeHtml"));
    }
}
