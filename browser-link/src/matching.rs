use url::Url;

/// Delivers the Hostname of the site, but only, if it is allowed to fill out:
/// HTTPS always, HTTP only for local development
pub fn page_host(page_url: &str) -> Option<String> {
    let url = Url::parse(page_url).ok()?;
    let host = url.host_str()?.to_lowercase();
    let local = host == "localhost" || host == "127.0.0.1";
    match url.scheme() {
        "https" => Some(host),
        "http" if local => Some(host),
        _ => None,
    }
}

/// Hostname of a saved entry, e.g. "github.com" or
/// "https://github.com/login". App Names like Steam have no point
/// and deliver 'None': They don't match any website
fn entry_host(entry_url: &str) -> Option<String> {
    let s = entry_url.trim();
    let with_scheme = if s.contains("://") {
        s.to_owned()
    } else {
        format!("https://{s}")
    };
    let host = Url::parse(&with_scheme).ok()?.host_str()?.to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_owned();
    if host.contains(".") || host == "localhost" {
        Some(host)
    } else {
        None
    }
}

/// Dies the Site match the entry?
/// Allowed: exactly the same domain or a subdomain of it
fn url_matches(entry_url: &str, page_host: &str) -> bool {
    match entry_host(entry_url) {
        Some(h) => page_host == h || page_host.ends_with(&format!(".{h}")),
        None => false,
    }
}

/// Matches any of the URLs of the Entry to the current site?
pub fn entry_matches_page(entry_urls: &[String], page_url: &str) -> bool {
    let Some(host) = page_host(page_url) else {
        return false;
    };
    entry_urls.iter().any(|u| url_matches(u, &host))
}