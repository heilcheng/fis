//! Site icons. An icon is fetched once from the site itself, in a cookie-less session,
//! and cached by host. Private tabs keep theirs in memory only.
use super::*;
use std::path::PathBuf;

thread_local! {
    static MEMORY: RefCell<HashMap<String, Option<Retained<NSImage>>>> = RefCell::new(HashMap::new());
    static PENDING: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}
/// Drop every cached icon, on disk and in memory.
pub fn forget_all() {
    let _ = std::fs::remove_dir_all(folder());
    MEMORY.with_borrow_mut(|m| m.clear());
}
fn folder() -> PathBuf {
    PathBuf::from(NSHomeDirectory().to_string()).join("Library/Application Support/fis/Icons")
}
fn file(host: &str) -> PathBuf {
    let safe: String = host.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect();
    folder().join(format!("{safe}.icon"))
}
fn decode(bytes: &[u8]) -> Option<Retained<NSImage>> {
    let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(bytes))?;
    (image.isValid() && image.size().width >= 1.).then_some(image)
}
/// The cached icon for a host, if one has been fetched.
pub fn get(host: &str) -> Option<Retained<NSImage>> {
    if host.is_empty() {
        return None;
    }
    if let Some(known) = MEMORY.with_borrow(|m| m.get(host).cloned()) {
        return known;
    }
    let found = std::fs::read(file(host)).ok().and_then(|bytes| decode(&bytes));
    if found.is_some() {
        MEMORY.with_borrow_mut(|m| m.insert(host.to_owned(), found.clone()));
    }
    found
}
/// Fetch an icon for a host from the first candidate address that returns an image.
pub fn want(host: &str, candidates: Vec<String>, persist: bool) {
    if host.is_empty() || MEMORY.with_borrow(|m| m.contains_key(host)) || std::fs::metadata(file(host)).is_ok() {
        return;
    }
    if !PENDING.with_borrow_mut(|p| p.insert(host.to_owned())) {
        return;
    }
    // Some sites refuse a direct request for their icon. DuckDuckGo's icon service is the
    // last resort, and learns only the site's name.
    let mut candidates = candidates;
    candidates.push(format!("https://icons.duckduckgo.com/ip3/{host}.ico"));
    fetch(host.to_owned(), candidates, persist);
}
fn fetch(host: String, mut candidates: Vec<String>, persist: bool) {
    let next = loop {
        if candidates.is_empty() {
            break None;
        }
        let text = candidates.remove(0);
        if text.starts_with("https://")
            && let Some(url) = NSURL::URLWithString(&ns(&text))
        {
            break Some(url);
        }
    };
    let Some(url) = next else {
        // Nothing usable. Remember that for this run so the site is not asked again.
        PENDING.with_borrow_mut(|p| p.remove(&host));
        MEMORY.with_borrow_mut(|m| m.insert(host, None));
        return;
    };
    // The completion runs on a background queue. Only plain data crosses back to the main
    // one. Icons over 1 MB are cut off while they stream.
    crate::capped::get(&url, 1_000_000, move |bytes| {
        dispatch2::DispatchQueue::main().exec_async(move || finish(host, candidates, bytes, persist));
    });
}
fn finish(host: String, candidates: Vec<String>, bytes: Option<Vec<u8>>, persist: bool) {
    let image = bytes.as_deref().and_then(decode);
    if image.is_none() {
        return fetch(host, candidates, persist);
    }
    if persist && let Some(bytes) = &bytes {
        let _ = std::fs::create_dir_all(folder()).and_then(|_| std::fs::write(file(&host), bytes));
    }
    PENDING.with_borrow_mut(|p| p.remove(&host));
    MEMORY.with_borrow_mut(|m| m.insert(host, image));
    with_app(|app| app.icons_changed());
}
/// The usual places a site keeps its icon.
pub fn guesses(origin: &str) -> Vec<String> {
    let origin = origin.trim_end_matches('/');
    vec![format!("{origin}/apple-touch-icon.png"), format!("{origin}/favicon.ico")]
}
/// Script that lists a page's declared icons, largest first, then the conventional path.
pub const DISCOVER: &str = "(()=>{const size=l=>parseInt((l.sizes&&l.sizes.value||'0').split('x')[0])||0;const links=[...document.querySelectorAll('link[rel~=\"icon\" i],link[rel=\"apple-touch-icon\" i],link[rel=\"apple-touch-icon-precomposed\" i]')].sort((a,b)=>size(b)-size(a)).map(l=>l.href).filter(h=>h.startsWith('https:'));return [...links.slice(0,3),location.origin+'/favicon.ico'].join('\\n')})()";
#[test]
fn icon_files_stay_inside_the_cache() {
    assert!(file("../../etc/passwd").ends_with(".._.._etc_passwd.icon"));
    assert_eq!(guesses("https://a.example/").len(), 2);
    assert!(guesses("https://a.example")[1].ends_with("a.example/favicon.ico"));
}
