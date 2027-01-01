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
fn share_exchange_redirects_to_canonical_resource_path() {
    let uri: Uri = "/w/private?view=all&share=secret&page=2".parse().unwrap();
    assert_eq!(canonical_resource_url(&uri), "/w/private?view=all&page=2");
}

#[test]
fn encoded_or_repeated_parameters_are_parsed_without_rejection() {
    let uri: Uri = "/w/private?%73hare=one&share=two".parse().unwrap();
    assert_eq!(
        share_token_from_query(uri.query()),
        (true, Some("one".into()))
    );
    assert_eq!(canonical_resource_url(&uri), "/w/private");
}

#[test]
fn malformed_share_parameter_is_still_removed_from_the_url() {
    let uri: Uri = "/w/private?share=%ZZ&keep=no".parse().unwrap();
    assert_eq!(share_token_from_query(uri.query()), (true, None));
    assert_eq!(canonical_resource_url(&uri), "/w/private?keep=no");
}

#[test]
fn page_shell_contains_only_titles_of_open_resources() {
    assert!(title_is_public(0, None));
    assert!(!title_is_public(1, None));
    assert!(!title_is_public(0, Some("hash")));
    assert!(!title_is_public(1, Some("hash")));
}

#[tokio::test]
async fn pages_allow_only_their_own_scripts() {
    let page = |title: &str| {
        let html = format!(
            "<title>{}</title><script nonce=\"__CSP_NONCE__\"></script>",
            escape_html(title)
        );
        crate::assets::html_response(html)
    };
    let policy = |response: &Response| {
        response.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap()
            .to_owned()
    };
    let (first, second) = (page("a"), page("__CSP_NONCE__"));
    let (first_policy, second_policy) = (policy(&first), policy(&second));
    assert_ne!(first_policy, second_policy);
    let scripts = second_policy
        .split(';')
        .find(|directive| directive.trim().starts_with("script-src "))
        .unwrap();
    assert!(!scripts.contains("unsafe"));
    let nonce = scripts
        .split("'nonce-")
        .nth(1)
        .unwrap()
        .trim_end_matches('\'');
    let body = axum::body::to_bytes(second.into_body(), 10_000)
        .await
        .unwrap();
    let body = String::from_utf8(body.to_vec()).unwrap();
    // The title does not receive the nonce, even when it looks like the placeholder.
    assert_eq!(body.matches(nonce).count(), 1, "{body}");
}
