use super::*;

fn urls(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn exact_domain_and_subdomains_match() {
    let e = urls(&["github.com"]);
    assert!(entry_matches_page(&e, "https://github.com/login"));
    assert!(entry_matches_page(&e, "https://gist.github.com/"));
    assert!(entry_matches_page(&urls(&["www.github.com"]), "https://github.com"));
}

#[test]
fn lookalike_domains_do_not_match() {
    let e = urls(&["github.com"]);
    assert!(!entry_matches_page(&e, "https://evil-github.com"));
    assert!(!entry_matches_page(&e, "https://github.com.evil.com"));
    assert!(!entry_matches_page(&e, "https://notgithub.com"));
}

#[test]
fn plain_http_is_rejected_except_localhost() {
    assert!(!entry_matches_page(&urls(&["github.com"]), "http://github.com"));
    assert!(entry_matches_page(&urls(&["localhost"]), "http://localhost:3000/login"));
}

#[test]
fn app_names_never_match_websites() {
    assert!(!entry_matches_page(&urls(&["Steam"]), "https://steam"));
    assert!(!entry_matches_page(&urls(&["Epic Games Launcher"]), "https://github.com"));
}

#[test]
fn entry_with_full_url_matches() {
    let e = urls(&["https://github.com/login"]);
    assert!(entry_matches_page(&e, "https://github.com/settings"));
}

#[test]
fn garbage_urls_do_not_match() {
    assert!(!entry_matches_page(&urls(&["github.com"]), "kein url"));
    assert!(!entry_matches_page(&urls(&["github.com"]), "javascript:alert(1)"));
}

#[test]
fn token_comparison_works() {
    assert!(tokens_equal("abc123", "abc123"));
    assert!(!tokens_equal("abc123", "abc124"));
    assert!(!tokens_equal("abc", "abc123"));
}

#[test]
fn request_json_has_expected_shape() {
    let r: Request =
        serde_json::from_str(r#"{"type":"search","url":"https://a.de"}"#).unwrap();
    assert_eq!(r, Request::Search { url: "https://a.de".into() });

    let s: Request = serde_json::from_str(r#"{"type":"status"}"#).unwrap();
    assert_eq!(s, Request::Status);
}