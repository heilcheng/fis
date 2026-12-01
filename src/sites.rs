use super::*;
pub fn run(m: MainThreadMarker, rule: &WKContentRuleList) -> Result<(), String> {
    let profile = NSUUID::UUID().UUIDString().to_string();
    let mut failures = 0;
    for site in [
        "https://github.com/",
        "https://www.wikipedia.org/",
        "https://www.youtube.com/",
        "https://www.figma.com/",
        "https://www.microsoft365.com/",
    ] {
        let v = webview(m, &profile, rule, rect(0., 0., 1000., 700.));
        let url = address(site).unwrap();
        unsafe {
            v.loadRequest(&NSURLRequest::requestWithURL(&url));
        }
        let until = Instant::now() + Duration::from_secs(20);
        let mut title = None;
        while Instant::now() < until {
            pump();
            if let Some(t) = unsafe { v.title() }
                && !t.is_empty()
                && unsafe { !v.isLoading() }
            {
                title = Some(t.to_string());
                break;
            }
        }
        if title.is_none() {
            failures += 1;
        }
        println!(
            "{site}\t{}\t{}",
            unsafe { v.URL() }
                .and_then(|u| u.absoluteString())
                .map(|u| u.to_string())
                .unwrap_or_default(),
            title.unwrap_or_else(|| "NO FINISHED TITLED PAGE".into())
        );
    }
    if failures > 0 {
        return Err(format!("{failures} smoke loads inconclusive"));
    }
    Ok(())
}
