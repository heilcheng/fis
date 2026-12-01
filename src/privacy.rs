//! Protections the shell adds on top of WebKit's own tracking prevention.

/// fis's starter list of advertising and analytics hosts. Requests to them are blocked
/// when they come from another site. It is a small hand-kept list, not EasyList.
pub const TRACKERS: [&str; 52] = [
    "doubleclick.net", "google-analytics.com", "googletagmanager.com", "googletagservices.com",
    "googlesyndication.com", "googleadservices.com", "adservice.google.com", "scorecardresearch.com",
    "quantserve.com", "hotjar.com", "mixpanel.com", "segment.io", "cdn.segment.com",
    "api.amplitude.com", "fullstory.com", "criteo.com", "criteo.net", "taboola.com", "outbrain.com",
    "adnxs.com", "rubiconproject.com", "pubmatic.com", "openx.net", "amazon-adsystem.com",
    "moatads.com", "chartbeat.com", "nr-data.net", "optimizely.com", "adsrvr.org",
    "casalemedia.com", "bluekai.com", "demdex.net", "omtrdc.net", "2o7.net", "krxd.net",
    "mathtag.com", "rlcdn.com", "smartadserver.com", "yieldmo.com", "zedo.com", "clarity.ms",
    "bat.bing.com", "analytics.tiktok.com", "ads-twitter.com", "analytics.twitter.com",
    "px.ads.linkedin.com", "sc-static.net", "hs-analytics.net", "hsadspixel.net",
    "facebook.com/tr", "bidswitch.net", "adform.net",
];
/// The list in WebKit's content-blocker JSON format.
pub fn tracker_rules() -> String {
    let rules: Vec<String> = TRACKERS
        .iter()
        .map(|host| {
            let pattern = host.replace('.', "\\\\.").replace('/', "\\\\/");
            let tail = if host.contains('/') { "" } else { "[:/]" };
            format!(
                "{{\"trigger\":{{\"url-filter\":\"^[^:]+:(//)?([^/]+\\\\.)?{pattern}{tail}\",\"load-type\":[\"third-party\"]}},\"action\":{{\"type\":\"block\"}}}}"
            )
        })
        .collect();
    format!("[{}]", rules.join(","))
}
fn tracking(key: &str) -> bool {
    key.starts_with("utm_")
        || matches!(
            key,
            "fbclid" | "igsh" | "igshid2" | "mibextid" | "mc_cid" | "gclid" | "dclid" | "gbraid" | "wbraid" | "msclkid" | "mc_eid" | "igshid"
                | "yclid" | "twclid" | "ttclid" | "_hsenc" | "_hsmi" | "vero_id" | "oly_enc_id"
        )
}
/// The address without click-tracking parameters, or None when it has none.
pub fn strip_tracking(url: &str) -> Option<String> {
    let (rest, fragment) = match url.split_once('#') {
        Some((rest, fragment)) => (rest, Some(fragment)),
        None => (url, None),
    };
    let (base, query) = rest.split_once('?')?;
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| !tracking(pair.split('=').next().unwrap_or("")))
        .collect();
    if kept.len() == query.split('&').count() {
        return None;
    }
    let mut clean = base.to_owned();
    if !kept.is_empty() {
        clean.push('?');
        clean.push_str(&kept.join("&"));
    }
    if let Some(fragment) = fragment {
        clean.push('#');
        clean.push_str(fragment);
    }
    Some(clean)
}
#[test]
fn tracking_parameters_are_removed() {
    assert_eq!(
        strip_tracking("https://a.example/p?utm_source=x&id=7&fbclid=abc#top").as_deref(),
        Some("https://a.example/p?id=7#top")
    );
    assert_eq!(strip_tracking("https://a.example/p?gclid=1").as_deref(), Some("https://a.example/p"));
    assert_eq!(strip_tracking("https://a.example/p?id=7"), None);
    assert_eq!(strip_tracking("https://a.example/p"), None);
}
#[test]
fn tracker_rules_are_well_formed() {
    let rules = tracker_rules();
    assert_eq!(rules.matches("\"type\":\"block\"").count(), TRACKERS.len());
    assert!(rules.contains("([^/]+\\\\.)?doubleclick\\\\.net[:/]"));
    assert!(rules.contains("facebook\\\\.com\\\\/tr\""));
}
