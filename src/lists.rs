//! Community blocklists. fis downloads each list from its publisher, converts it to
//! WebKit's content-blocker format with Brave's adblock-rust, and hands it to WebKit to
//! compile. WebKit then blocks matching requests itself, with no callback into fis.
//!
//! The lists are not bundled. They are fetched over HTTPS in a cookie-less session, at
//! first launch and again when they are a week old, so each keeps its own licence.
use super::*;
use adblock::lists::{FilterSet, ParseOptions};

pub struct Source {
    pub id: &'static str,
    pub name: &'static str,
    /// Empty for a list fis generates itself.
    pub url: &'static str,
    pub licence: &'static str,
    /// For Disconnect's JSON: which categories to take. Empty for filter-list text.
    pub categories: &'static [&'static str],
    /// Off until the user, or Private mode, turns it on.
    pub optional: bool,
}
const DISCONNECT: &str = "https://raw.githubusercontent.com/disconnectme/disconnect-tracking-protection/master/services.json";
const DISCONNECT_LICENCE: &str = "CC BY-NC-SA 4.0, Disconnect, Inc.";
/// Domains Meta serves trackers, pixels and embeds from. Blocked on every site that is
/// not one of these, so Meta cannot see which other sites you visit.
pub const META: [&str; 17] = [
    "facebook.com", "facebook.net", "fbcdn.net", "fbsbx.com", "fb.com", "fb.me", "instagram.com", "cdninstagram.com",
    "whatsapp.com", "whatsapp.net", "messenger.com", "m.me", "threads.net", "threads.com", "meta.com", "atdmt.com", "oculus.com",
];
pub const SOURCES: [Source; 7] = [
    Source { id: "fis-list-meta", name: "Meta on other sites", url: "", licence: "fis", categories: &[], optional: false },
    Source { id: "fis-list-disconnect-fp", name: "Fingerprinters and miners", url: DISCONNECT, licence: DISCONNECT_LICENCE, categories: &["FingerprintingInvasive", "Cryptomining"], optional: false },
    Source { id: "fis-list-disconnect-social", name: "All social trackers", url: DISCONNECT, licence: DISCONNECT_LICENCE, categories: &["Social"], optional: true },
    Source { id: "fis-list-disconnect-fp-wide", name: "Wider fingerprinting list", url: DISCONNECT, licence: DISCONNECT_LICENCE, categories: &["FingerprintingGeneral"], optional: true },
    Source { id: "fis-list-easylist", name: "EasyList", url: "https://easylist.to/easylist/easylist.txt", licence: "GPL-3.0 or CC BY-SA 3.0", categories: &[], optional: false },
    Source { id: "fis-list-easyprivacy", name: "EasyPrivacy", url: "https://easylist.to/easylist/easyprivacy.txt", licence: "GPL-3.0 or CC BY-SA 3.0", categories: &[], optional: false },
    Source {
        id: "fis-list-peterlowe",
        name: "Peter Lowe's list",
        url: "https://pgl.yoyo.org/adservers/serverlist.php?hostformat=adblockplus&showintro=0&mimetype=plaintext",
        licence: "McRae General Public License or CC BY-SA 4.0",
        categories: &[],
        optional: false,
    },
];
/// Bumped when conversion changes, so stored lists are converted again.
const CONVERSION: &str = "2";
const CONVERSION_KEY: &str = "lists-conversion";
/// A list is refreshed when it is older than this.
const MAX_AGE: i64 = 7 * 24 * 3600;

#[derive(Clone, Default)]
pub struct State {
    /// Switched off by the user. The list stays compiled but is not applied.
    pub off: bool,
    pub rules: usize,
    /// Empty when ready. Otherwise what is happening or what went wrong.
    pub note: String,
    pub list: Option<Retained<WKContentRuleList>>,
}
thread_local! {
    /// Lists the user added by address. Each lives for the rest of the run once made.
    static CUSTOM: RefCell<Vec<&'static Source>> = const { RefCell::new(Vec::new()) };
    static STATES: RefCell<HashMap<&'static str, State>> = RefCell::new(HashMap::new());
}
fn update(id: &'static str, change: impl FnOnce(&mut State)) {
    STATES.with_borrow_mut(|all| change(all.entry(id).or_default()));
    with_app(|app| app.lists_changed());
}
/// Built-in lists, then the user's own.
pub fn all() -> Vec<&'static Source> {
    let mut every: Vec<&'static Source> = SOURCES.iter().collect();
    CUSTOM.with_borrow(|custom| every.extend(custom.iter().copied()));
    every
}
pub fn is_custom(source: &Source) -> bool {
    source.id.starts_with("fis-list-custom-")
}
fn remember(url: &str) -> &'static Source {
    let hash = url.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3));
    let name = url.split('/').nth(2).unwrap_or(url).to_owned();
    let source: &'static Source = Box::leak(Box::new(Source {
        id: Box::leak(format!("fis-list-custom-{hash:016x}").into_boxed_str()),
        name: Box::leak(name.into_boxed_str()),
        url: Box::leak(url.to_owned().into_boxed_str()),
        licence: "set by its publisher",
        categories: &[],
        optional: false,
    }));
    CUSTOM.with_borrow_mut(|custom| {
        if !custom.iter().any(|c| c.id == source.id) {
            custom.push(source);
        }
    });
    source
}
/// Each list with its state, in display order.
pub fn status() -> Vec<(&'static Source, State)> {
    all().into_iter().map(|s| (s, STATES.with_borrow(|states| states.get(s.id).cloned().unwrap_or_default()))).collect()
}
/// Filter rules that block one company's domains everywhere except on its own sites.
fn entity_rules(domains: &[String]) -> String {
    let own: Vec<String> = domains.iter().map(|d| format!("~{d}")).collect();
    domains.iter().map(|d| format!("||{d}^$third-party,domain={}\n", own.join("|"))).collect()
}
pub fn meta_rules() -> String {
    entity_rules(&META.iter().map(|d| d.to_string()).collect::<Vec<_>>())
}
/// Turn chosen categories of Disconnect's services.json into filter rules. Each company's
/// domains stay usable on that company's own sites.
pub fn disconnect_rules(json: &str, categories: &[&str]) -> Result<String, String> {
    let data: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let mut rules = String::new();
    for category in categories {
        let Some(companies) = data["categories"][*category].as_array() else { continue };
        for company in companies {
            let Some(entries) = company.as_object() else { continue };
            for sites in entries.values().filter_map(|v| v.as_object()) {
                let mut domains: Vec<String> = Vec::new();
                for (home, list) in sites {
                    // The key is the company's own site. Only arrays hold tracker domains.
                    let Some(list) = list.as_array() else { continue };
                    if let Some(host) = home.split('/').nth(2) {
                        domains.push(host.trim_start_matches("www.").to_owned());
                    }
                    domains.extend(list.iter().filter_map(|d| d.as_str()).map(str::to_owned));
                }
                domains.retain(|d| d.contains('.') && d.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-'));
                domains.sort();
                domains.dedup();
                rules.push_str(&entity_rules(&domains));
            }
        }
    }
    if rules.is_empty() { Err("the list had none of the expected categories".into()) } else { Ok(rules) }
}
/// Turn one list on or off.
pub fn toggle(db: &Connection, source: &'static Source) {
    let off = !STATES.with_borrow(|all| all.get(source.id).is_some_and(|s| s.off));
    set_off(db, source, off);
}
/// Lists that are off unless the user or Private mode asks for them.
pub fn set_optional(db: &Connection, on: bool) {
    for source in SOURCES.iter().filter(|s| s.optional) {
        set_off(db, source, !on);
    }
}
pub fn set_off(db: &Connection, source: &'static Source, off: bool) {
    if let Err(e) = store::set_list_off(db, source.id, off) {
        eprintln!("List switch: {e}");
    }
    if !off && STATES.with_borrow(|all| all.get(source.id).is_none_or(|s| s.list.is_none())) {
        refresh(source);
    }
    update(source.id, |s| s.off = off);
}
/// Add a list by its HTTPS address. It is fetched and compiled like the built-in ones.
pub fn add(db: &Connection, url: &str) -> Result<(), &'static str> {
    let url = url.trim();
    if !url.starts_with("https://") || NSURL::URLWithString(&ns(url)).and_then(|u| u.host()).is_none() {
        return Err("A list needs a full https:// address.");
    }
    if all().iter().any(|s| s.url == url) {
        return Err("That list is already here.");
    }
    store::add_custom_list(db, url).map_err(|_| "The list could not be saved.")?;
    refresh(remember(url));
    Ok(())
}
pub fn remove(m: MainThreadMarker, db: &Connection, source: &'static Source) {
    if !is_custom(source) {
        return;
    }
    let _ = store::remove_custom_list(db, source.url, source.id);
    CUSTOM.with_borrow_mut(|custom| custom.retain(|c| c.id != source.id));
    STATES.with_borrow_mut(|all| all.remove(source.id));
    if let Some(store) = unsafe { WKContentRuleListStore::defaultStore(m) } {
        let done = RcBlock::new(|_: *mut NSError| {});
        unsafe { store.removeContentRuleListForIdentifier_completionHandler(Some(&ns(source.id)), Some(&done)) };
    }
    with_app(|app| app.lists_changed());
}
/// Who publishes each list and under which licence.
pub fn credits() -> String {
    all().iter().map(|s| format!("{}: {} ({})", s.name, s.url.split('/').nth(2).unwrap_or(""), s.licence)).collect::<Vec<_>>().join("\n")
}
pub fn total() -> usize {
    STATES.with_borrow(|all| all.values().filter(|s| s.list.is_some() && !s.off).map(|s| s.rules).sum())
}
/// Add every compiled list to a page's rule set.
pub fn attach(to: &WKUserContentController) {
    STATES.with_borrow(|all| {
        for source in self::all() {
            if let Some(list) = all.get(source.id).filter(|s| !s.off).and_then(|s| s.list.as_ref()) {
                unsafe { to.addContentRuleList(list) };
            }
        }
    });
}
/// WebKit's rules have no separator class, and the converter drops the `^` after a host,
/// so `||m.me^` would also block `m.media-amazon.com`, and `||ads.example^` every host
/// that starts the same way. A host always ends at a slash in the addresses WebKit
/// matches, so a `^` right after the host becomes `/`, which converts exactly.
fn anchor_host(line: &str) -> std::borrow::Cow<'_, str> {
    let Some(rest) = line.strip_prefix("||") else { return line.into() };
    let host = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-')).unwrap_or(rest.len());
    if host > 0 && rest[host..].starts_with('^') {
        format!("||{}/{}", &rest[..host], &rest[host + 1..]).into()
    } else {
        line.into()
    }
}
/// Convert filter-list text to WebKit content-blocker JSON. Returns the JSON and rule count.
pub fn convert(text: &str) -> Result<(String, usize), String> {
    // Conversion needs the set built in debug mode, which keeps each rule's source text.
    let mut set = FilterSet::new(true);
    for line in text.lines() {
        // Lines adblock-rust cannot parse are skipped, as every blocker does.
        let _ = set.add_filter(&anchor_host(line), ParseOptions::default());
    }
    let (rules, _) = set.into_content_blocking().map_err(|_| "the list could not be converted".to_owned())?;
    if rules.is_empty() {
        return Err("the list had no usable rules".into());
    }
    let json = serde_json::to_string(&rules).map_err(|e| e.to_string())?;
    Ok((json, rules.len()))
}
/// At launch: reuse lists WebKit compiled earlier, and fetch any that are missing or old.
pub fn start(m: MainThreadMarker, db: &Connection, now: i64) {
    let Some(store) = (unsafe { WKContentRuleListStore::defaultStore(m) }) else { return };
    let waiting = Rc::new(Cell::new(0));
    for url in store::custom_lists(db).unwrap_or_default() {
        remember(&url);
    }
    // Lists converted before hosts were anchored are converted again, once.
    let stale = store::blob(db, CONVERSION_KEY).as_deref() != Some(CONVERSION.as_bytes());
    if stale {
        let _ = store::set_blob(db, CONVERSION_KEY, CONVERSION.as_bytes());
    }
    for source in all() {
        let (rules, fetched) = store::list(db, source.id).unwrap_or((0, 0));
        let fetched = if stale { 0 } else { fetched };
        // An optional list nobody has touched yet starts off.
        if source.optional && rules == 0 && !store::list_off(db, source.id) && !store::list_seen(db, source.id) {
            let _ = store::set_list_off(db, source.id, true);
        }
        let _ = store::see_list(db, source.id);
        let off = store::list_off(db, source.id);
        STATES.with_borrow_mut(|all| all.entry(source.id).or_default().off = off);
        if off {
            continue;
        }
        if rules == 0 || now - fetched > MAX_AGE {
            refresh(source);
        }
        if rules == 0 {
            continue;
        }
        let id = source.id;
        waiting.set(waiting.get() + 1);
        let answered = waiting.clone();
        let found = RcBlock::new(move |list: *mut WKContentRuleList, _: *mut NSError| {
            answered.set(answered.get() - 1);
            match unsafe { Retained::retain(list) } {
            Some(list) => update(id, |s| {
                // A refresh that finished first wins.
                if s.list.is_none() {
                    *s = State { off: s.off, rules, note: String::new(), list: Some(list) };
                }
            }),
            None => {
                if let Some(source) = self::all().into_iter().find(|s| s.id == id) {
                    refresh(source);
                }
            }
            }
        });
        unsafe { store.lookUpContentRuleListForIdentifier_completionHandler(Some(&ns(id)), Some(&found)) };
    }
    // Wait briefly for the stored lists, so the first page of the session is covered too.
    let until = Instant::now() + Duration::from_secs(3);
    while waiting.get() > 0 && Instant::now() < until {
        pump();
    }
}
pub fn refresh_all() {
    for source in all() {
        if !STATES.with_borrow(|states| states.get(source.id).is_some_and(|s| s.off)) {
            refresh(source);
        }
    }
}
fn refresh(source: &'static Source) {
    let busy = STATES.with_borrow(|all| all.get(source.id).is_some_and(|s| s.note.starts_with("Downloading") || s.note.starts_with("Compiling")));
    if busy {
        return;
    }
    // A list fis writes itself needs no download.
    if source.url.is_empty() {
        return match convert(&meta_rules()) {
            Ok((json, rules)) => compile(source.id, json, rules),
            Err(reason) => update(source.id, |s| s.note = format!("Failed: {reason}")),
        };
    }
    let Some(url) = NSURL::URLWithString(&ns(source.url)) else { return };
    update(source.id, |s| s.note = "Downloading".into());
    let id = source.id;
    let categories = source.categories;
    // Runs on a background queue, which is also where the conversion is done. The
    // download is cut off past 30 MB while it streams.
    crate::capped::get(&url, 30_000_000, move |body| {
        let outcome = match body.filter(|b| b.len() > 1000) {
            Some(bytes) => {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                if categories.is_empty() { convert(&text) } else { disconnect_rules(&text, categories).and_then(|rules| convert(&rules)) }
            }
            None => Err("the download failed".to_owned()),
        };
        dispatch2::DispatchQueue::main().exec_async(move || match outcome {
            Ok((json, rules)) => compile(id, json, rules),
            Err(reason) => update(id, |s| s.note = format!("Failed: {reason}")),
        });
    });
}
fn compile(id: &'static str, json: String, rules: usize) {
    let Some(m) = MainThreadMarker::new() else { return };
    let Some(store) = (unsafe { WKContentRuleListStore::defaultStore(m) }) else { return };
    update(id, |s| s.note = "Compiling".into());
    let ready = RcBlock::new(move |list: *mut WKContentRuleList, error: *mut NSError| match unsafe { Retained::retain(list) } {
        Some(list) => {
            let fetched = unsafe { NSDate::date().timeIntervalSince1970() } as i64;
            with_app(|app| {
                if let Err(e) = store::set_list(&app.ui().db, id, rules, fetched) {
                    eprintln!("List record: {e}");
                }
            });
            update(id, |s| *s = State { off: s.off, rules, note: String::new(), list: Some(list) });
        }
        None => {
            let reason = unsafe { error.as_ref() }.map(|e| e.localizedDescription().to_string()).unwrap_or_default();
            update(id, |s| s.note = format!("Failed: WebKit rejected the list. {reason}"));
        }
    });
    unsafe { store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(Some(&ns(id)), Some(&ns(&json)), Some(&ready)) };
}
#[test]
fn company_lists_spare_the_company_itself() {
    let (json, count) = convert(&meta_rules()).unwrap();
    assert!(count >= 1, "{json}");
    assert!(json.contains("third-party") && json.contains("unless-domain") && json.contains("*instagram.com"));
    let sample = r#"{"categories":{"FingerprintingInvasive":[{"Acme":{"https://www.acme.example/":["fp.acme-cdn.example","acme.example"],"performance":"true"}}],"Social":[{"Other":{"http://o.example/":["o.example"]}}]}}"#;
    let rules = disconnect_rules(sample, &["FingerprintingInvasive"]).unwrap();
    assert!(rules.contains("||fp.acme-cdn.example^$third-party,domain=~acme.example|~fp.acme-cdn.example"));
    assert!(!rules.contains("o.example"));
    assert!(disconnect_rules(sample, &["Missing"]).is_err());
    assert!(disconnect_rules("not json", &["Social"]).is_err());
}
#[test]
fn filter_lists_become_webkit_rules() {
    let (json, count) = convert("! comment\n||ads.example.com^\n||tracker.example.net^$third-party\nexample.org##.ad-banner\n@@||ads.example.com/allowed.js\n").unwrap();
    assert!((3..=6).contains(&count), "rule count {count}");
    assert!(json.contains("ads\\\\.example\\\\.com") && json.contains("css-display-none") && json.contains("ignore-previous-rules"));
    assert!(convert("! only a comment\n").is_err());
}


#[test]
fn hosts_stay_whole() {
    assert_eq!(anchor_host("||m.me^$third-party"), "||m.me/$third-party");
    assert_eq!(anchor_host("||ads.example^"), "||ads.example/");
    assert_eq!(anchor_host("||site.com/path^"), "||site.com/path^");
    assert_eq!(anchor_host("example.com##.ad"), "example.com##.ad");
    let (json, _) = convert("||m.me^$third-party\n").unwrap();
    assert!(json.contains("m\\\\.me/"), "{json}");
}
