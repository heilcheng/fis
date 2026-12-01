//! Reading mode. The page is read by a script in a separate content world, which returns
//! plain text blocks. fis builds a new document from them, escaping every string itself,
//! and shows it in its own web view laid over the tab. That view has no network, no
//! cookies and no link to the original page. Highlights and notes live in it, and reach
//! the database through one message handler that exists only on that view.
use super::*;
use serde_json::Value;

const EXTRACT: &str = include_str!("extract.js");
const SCRIPT: &str = include_str!("reader.js");
const TEMPLATE: &str = include_str!("reader.html");
const HANDLER: &str = "fisReader";
const WORLD: &str = "fis-reader";
const EXTRACT_WORLD: &str = "fis-reader-extract";
/// Under this many characters a page is not an article.
const MIN_CHARS: usize = 600;
thread_local! {
    /// How many times reading mode has waited for the page in front to finish loading.
    static READ_TRIES: Cell<u32> = const { Cell::new(0) };
}
const MAX_CHARS: usize = 1_500_000;
const MAX_BLOCKS: usize = 3000;
const QUOTE: usize = 2000;
const NOTE: usize = 10_000;
const CONTEXT: usize = 200;
const COPY: usize = 500_000;
/// The controls the reader page carries. Plain markup, with no page text in it.
const CHROME: &str = r#"<div id="bar" class="glass"><button id="sz-down" aria-label="Smaller text" title="Smaller text">A&minus;</button><button id="sz-up" aria-label="Larger text" title="Larger text">A+</button><span class="sep"></span><button class="theme" data-t="0" aria-label="Paper" title="Paper"></button><button class="theme" data-t="1" aria-label="Sepia" title="Sepia"></button><button class="theme" data-t="2" aria-label="Night" title="Night"></button><span class="sep"></span><button id="w-cycle" title="Column width">Width</button><span class="sep"></span><button id="nb-toggle" title="Highlights and notes on this page"><span id="nb-count">Notes</span></button><span class="sep"></span><button id="exit" title="Back to the page">Done</button></div>
<div id="sel" class="glass"><button class="dot yellow" data-c="yellow" aria-label="Yellow highlight" title="Yellow"></button><button class="dot green" data-c="green" aria-label="Green highlight" title="Green"></button><button class="dot blue" data-c="blue" aria-label="Blue highlight" title="Blue"></button><button class="dot pink" data-c="pink" aria-label="Pink highlight" title="Pink"></button><button id="note-btn">Note</button></div>
<div id="ed" class="glass"><div class="row"><div class="dots"><button class="dot yellow" data-c="yellow" aria-label="Yellow"></button><button class="dot green" data-c="green" aria-label="Green"></button><button class="dot blue" data-c="blue" aria-label="Blue"></button><button class="dot pink" data-c="pink" aria-label="Pink"></button></div><button id="ed-remove" class="danger">Remove</button></div><textarea maxlength="10000" placeholder="Add a note" aria-label="Note"></textarea><div class="row"><span></span><button id="ed-done">Done</button></div></div>
<aside id="nb" class="glass"><header><span>Notebook</span><button id="nb-close">Close</button></header><ol></ol><div style="padding:6px 8px 8px"><button id="nb-copy">Copy as Markdown</button></div></aside>"#;

pub struct Session {
    view: Retained<WKWebView>,
    /// The page's address without its fragment, which is what highlights are filed under.
    url: String,
}
pub struct Reader {
    pub button: Retained<NSButton>,
    sessions: RefCell<HashMap<i64, Session>>,
    all: RefCell<Option<Retained<NSWindow>>>,
}
impl Reader {
    /// The book button at the right end of the address field, next to the star.
    pub fn new(m: MainThreadMarker, target: &AnyObject, pill: &NSView) -> Reader {
        let button = ui::icon_button(m, "book", 11.5, "Reader Mode", target, sel!(toggleReader:));
        button.setFrame(rect(SIDEBAR - 24. - 76., 6., 22., 22.));
        button.setHidden(true);
        pill.addSubview(&button);
        Reader { button, sessions: Default::default(), all: Default::default() }
    }
}
/// The window a reader page belongs to: the one reading that tab, or for the page of
/// every highlight, the window in front.
fn reader_owner(tab: i64, all: bool) -> Option<Retained<Controller>> {
    if all {
        return front();
    }
    windows().into_iter().find(|w| w.ui().reader.sessions.borrow().contains_key(&tab))
}

// ---- Messages from the reader page ----

/// What the reader page may ask for. Anything else is dropped.
#[derive(Debug, PartialEq)]
pub enum Msg {
    Add { token: i64, quote: String, prefix: String, suffix: String, colour: String, note: String },
    Update { id: i64, colour: Option<String>, note: Option<String> },
    Delete { id: i64 },
    Pref { key: &'static str, value: i64 },
    Copy(String),
    Open(String),
    Exit,
}
/// Check a message against the exact shape, types and limits each kind allows.
pub fn parse(text: &str) -> Option<Msg> {
    if text.len() > COPY * 4 + 4096 {
        return None;
    }
    let v: Value = serde_json::from_str(text).ok()?;
    let o = v.as_object()?;
    let kind = o.get("t")?.as_str()?;
    // Every key must be one the kind allows, and every required key must be there.
    let shape = |required: &[&str], optional: &[&str]| {
        required.iter().all(|k| o.contains_key(*k)) && o.keys().all(|k| k == "t" || required.contains(&k.as_str()) || optional.contains(&k.as_str()))
    };
    let string = |key: &str, limit: usize, nonempty: bool| -> Option<String> {
        let s = o.get(key)?.as_str()?;
        (s.chars().count() <= limit && !s.contains('\0') && (!nonempty || !s.trim().is_empty())).then(|| s.to_owned())
    };
    let id = |key: &str| -> Option<i64> { o.get(key)?.as_i64().filter(|n| *n > 0 && *n < 1 << 53) };
    let colour = |key: &str| -> Option<String> {
        let c = o.get(key)?.as_str()?;
        store::COLOURS.contains(&c).then(|| c.to_owned())
    };
    match kind {
        "add" if shape(&["token", "quote", "prefix", "suffix", "colour", "note"], &[]) => Some(Msg::Add {
            token: o.get("token")?.as_i64().filter(|n| (0..1 << 31).contains(n))?,
            quote: string("quote", QUOTE, true)?,
            prefix: string("prefix", CONTEXT, false)?,
            suffix: string("suffix", CONTEXT, false)?,
            colour: colour("colour")?,
            note: string("note", NOTE, false)?,
        }),
        "update" if shape(&["id"], &["colour", "note"]) && (o.contains_key("colour") || o.contains_key("note")) => Some(Msg::Update {
            id: id("id")?,
            colour: if o.contains_key("colour") { Some(colour("colour")?) } else { None },
            note: if o.contains_key("note") { Some(string("note", NOTE, false)?) } else { None },
        }),
        "delete" if shape(&["id"], &[]) => Some(Msg::Delete { id: id("id")? }),
        "pref" if shape(&["key", "value"], &[]) => {
            let value = o.get("value")?.as_i64()?;
            let (key, limit) = match o.get("key")?.as_str()? {
                "size" => ("rsize", settings::READER_SIZES.len()),
                "theme" => ("rtheme", settings::READER_THEMES.len()),
                "width" => ("rwidth", settings::READER_WIDTHS.len()),
                _ => return None,
            };
            (0..limit as i64).contains(&value).then_some(Msg::Pref { key, value })
        }
        "copy" if shape(&["text"], &[]) => Some(Msg::Copy(string("text", COPY, true)?)),
        "open" if shape(&["url"], &[]) => Some(Msg::Open(string("url", 2048, true)?)),
        "exit" if shape(&[], &[]) => Some(Msg::Exit),
        _ => None,
    }
}

struct BridgeState {
    /// The tab this reader belongs to. Negative for a private tab.
    tab: i64,
    /// The window that lists every highlight rather than one article.
    all: bool,
}
define_class!(
    #[unsafe(super=NSObject)]
    #[thread_kind=MainThreadOnly]
    #[name="FisReaderBridge"]
    #[ivars=BridgeState]
    struct Bridge;
    unsafe impl NSObjectProtocol for Bridge {}
    unsafe impl WKScriptMessageHandler for Bridge {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        unsafe fn received(&self, _: &WKUserContentController, message: &WKScriptMessage) {
            if !unsafe { message.frameInfo().isMainFrame() } {
                return;
            }
            let body = unsafe { message.body() };
            let (Some(text), Some(view)) = (body.downcast_ref::<NSString>(), unsafe { message.webView() }) else { return };
            let (tab, all) = (self.ivars().tab, self.ivars().all);
            let text = text.to_string();
            if let Some(owner) = reader_owner(tab, all) {
                owner.reader_message(tab, all, &text, &view);
            }
        }
    }
    // The reader page never navigates. Its own document is the only thing it loads.
    unsafe impl WKNavigationDelegate for Bridge {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        unsafe fn decide(&self, _: &WKWebView, action: &WKNavigationAction, decide: &block2::DynBlock<dyn Fn(WKNavigationActionPolicy)>) {
            let first = unsafe { action.navigationType() } == WKNavigationType::Other
                && unsafe { action.request().URL() }.and_then(|u| u.absoluteString()).is_some_and(|u| u.to_string() == store::BLANK);
            decide.call((if first { WKNavigationActionPolicy::Allow } else { WKNavigationActionPolicy::Cancel },));
        }
    }
);
impl Bridge {
    fn new(m: MainThreadMarker, tab: i64, all: bool) -> Retained<Bridge> {
        let this = Bridge::alloc(m).set_ivars(BridgeState { tab, all });
        unsafe { msg_send![super(this), init] }
    }
}

// ---- Building the document ----

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            '\0' => {}
            c => o.push(c),
        }
    }
    o
}
/// Fill `{{name}}` slots in one pass. Inserted text is never scanned again, so a page
/// that contains "{{title}}" gets it back as plain text.
fn fill(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len() + 4096);
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            out.push_str(&rest[start..]);
            return out;
        };
        let key = &after[..end];
        match vars.iter().find(|v| v.0 == key) {
            Some(v) => out.push_str(v.1),
            None => {
                out.push_str("{{");
                out.push_str(key);
                out.push_str("}}");
            }
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}
fn cjk(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}')
}
/// Minutes to read, at about 230 words or 400 Chinese, Japanese or Korean characters a minute.
fn minutes(text: &str) -> usize {
    let (mut words, mut wide, mut inside) = (0usize, 0usize, false);
    for c in text.chars() {
        if cjk(c) {
            wide += 1;
            inside = false;
        } else if c.is_whitespace() {
            inside = false;
        } else if !inside {
            words += 1;
            inside = true;
        }
    }
    (words as f64 / 230. + wide as f64 / 400.).ceil().max(1.) as usize
}
/// Text runs as markup. Only the three emphasis flags are understood.
fn runs(v: Option<&Value>, plain: &mut String) -> String {
    let mut html = String::new();
    for run in v.and_then(Value::as_array).into_iter().flatten().take(2000) {
        let Some(pair) = run.as_array() else { continue };
        let Some(text) = pair.first().and_then(Value::as_str) else { continue };
        plain.push_str(text);
        let body = esc(text).replace('\n', "<br>");
        match pair.get(1).and_then(Value::as_str) {
            Some("i") => html.push_str(&format!("<em>{body}</em>")),
            Some("b") => html.push_str(&format!("<strong>{body}</strong>")),
            Some("c") => html.push_str(&format!("<code>{body}</code>")),
            _ => html.push_str(&body),
        }
    }
    html
}
pub struct Article {
    pub title: String,
    /// Header and body markup.
    pub html: String,
    pub chars: usize,
}
/// Turn what the extractor returned into markup. Page markup is never passed on: every
/// string is escaped here and only tags fis writes itself appear.
pub fn article(json: &str) -> Option<Article> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = |key: &str, limit: usize| -> String { v.get(key).and_then(Value::as_str).unwrap_or("").chars().take(limit).collect::<String>().trim().to_owned() };
    let (title, byline, site) = (text("title", 300), text("byline", 120), text("site", 100));
    let mut body = String::new();
    let mut all = String::new();
    let mut chars = 0usize;
    for block in v.get("blocks").and_then(Value::as_array)?.iter().take(MAX_BLOCKS) {
        if chars > MAX_CHARS {
            break;
        }
        let mut plain = String::new();
        let kind = block.get("k").and_then(Value::as_str).unwrap_or("");
        match kind {
            "h2" | "h3" | "h4" | "p" => {
                let inner = runs(block.get("t"), &mut plain);
                if !plain.trim().is_empty() {
                    body.push_str(&format!("<{kind}>{inner}</{kind}>"));
                }
            }
            "quote" => {
                let inner = runs(block.get("t"), &mut plain);
                if !plain.trim().is_empty() {
                    body.push_str(&format!("<blockquote>{inner}</blockquote>"));
                }
            }
            "caption" => {
                let inner = runs(block.get("t"), &mut plain);
                if !plain.trim().is_empty() {
                    body.push_str(&format!("<p class=\"cap\">{inner}</p>"));
                }
            }
            "pre" => {
                if let Some(code) = block.get("x").and_then(Value::as_str).filter(|c| !c.trim().is_empty()) {
                    plain.push_str(code);
                    body.push_str(&format!("<pre>{}</pre>", esc(code)));
                }
            }
            "ul" | "ol" => {
                let mut items = String::new();
                for item in block.get("items").and_then(Value::as_array).into_iter().flatten().take(200) {
                    let inner = runs(Some(item), &mut plain);
                    plain.push('\n');
                    items.push_str(&format!("<li>{inner}</li>"));
                }
                if !plain.trim().is_empty() {
                    body.push_str(&format!("<{kind}>{items}</{kind}>"));
                }
            }
            "table" => {
                let mut rows = String::new();
                for row in block.get("rows").and_then(Value::as_array).into_iter().flatten().take(80) {
                    rows.push_str("<tr>");
                    for cell in row.as_array().into_iter().flatten().take(12) {
                        rows.push_str(&format!("<td>{}</td>", runs(Some(cell), &mut plain)));
                        plain.push(' ');
                    }
                    rows.push_str("</tr>");
                }
                if !plain.trim().is_empty() {
                    body.push_str(&format!("<table>{rows}</table>"));
                }
            }
            _ => {}
        }
        chars += plain.chars().count();
        all.push_str(&plain);
        all.push('\n');
    }
    let mut meta = String::new();
    for part in [byline.clone(), site.clone(), format!("{} min read", minutes(&all))] {
        if !part.is_empty() {
            meta.push_str(&format!("<span>{}</span>", esc(&part)));
        }
    }
    let title_html = if title.is_empty() { "Untitled".to_owned() } else { esc(&title) };
    let html = format!("<header><h1 id=\"title\">{title_html}</h1><div class=\"meta\">{meta}</div></header>\n<div id=\"body\">{body}</div>");
    Some(Article { title, html, chars })
}
/// JSON for the reader script, safe inside a script data block.
fn highlights_json(list: &[store::Highlight]) -> String {
    let items: Vec<Value> = list
        .iter()
        .map(|h| serde_json::json!({"id": h.id, "quote": h.quote, "prefix": h.prefix, "suffix": h.suffix, "colour": h.colour, "note": h.note}))
        .collect();
    Value::Array(items).to_string().replace('<', "\\u003c")
}
fn theme_background(theme: usize) -> u32 {
    [0xfbf7ee, 0xf2e5c7, 0x131416][theme.min(2)]
}
/// The whole reader document for one article.
pub fn page(article: &Article, url: &str, saved: &[store::Highlight], now: &settings::Settings) -> String {
    let (size, width) = (now.reader_size.to_string(), now.reader_width.to_string());
    fill(
        TEMPLATE,
        &[
            ("title", &esc(&article.title)),
            ("mode", "page"),
            ("theme", settings::READER_THEMES[now.reader_theme]),
            ("size", &size),
            ("width", &width),
            ("fs", &settings::READER_SIZES[now.reader_size].to_string()),
            ("w", &settings::READER_WIDTHS[now.reader_width].to_string()),
            ("url", &esc(url)),
            ("content", &article.html),
            ("chrome", CHROME),
            ("highlights", &highlights_json(saved)),
        ],
    )
}
/// The document that lists every saved highlight, grouped by page.
pub fn all_page(list: &[store::Highlight], now: &settings::Settings) -> String {
    let mut content = String::from("<header><h1 id=\"title\">All highlights</h1><div class=\"meta\"><span>Saved from reading mode</span></div></header>\n");
    if list.is_empty() {
        content.push_str("<p>Nothing yet. Open a page in reading mode and select some text.</p>");
    }
    let mut last = "";
    for h in list {
        if h.url != last {
            if !last.is_empty() {
                content.push_str("</section>");
            }
            let safe = esc(&h.url);
            content.push_str(&format!("<section data-page=\"{safe}\"><h2><button data-open=\"{safe}\" title=\"Open this page\">{safe}</button></h2>"));
            last = &h.url;
        }
        let colour = if store::COLOURS.contains(&h.colour.as_str()) { h.colour.as_str() } else { "yellow" };
        content.push_str(&format!("<div class=\"item {colour}\"><p class=\"q\">{}</p>", esc(&h.quote)));
        if !h.note.is_empty() {
            content.push_str(&format!("<p class=\"n\">{}</p>", esc(&h.note)));
        }
        content.push_str("</div>");
    }
    if !last.is_empty() {
        content.push_str("</section><button id=\"copyall\">Copy all as Markdown</button>");
    }
    fill(
        TEMPLATE,
        &[
            ("title", "All highlights"),
            ("mode", "all"),
            ("theme", settings::READER_THEMES[now.reader_theme]),
            ("size", &now.reader_size.to_string()),
            ("width", &now.reader_width.to_string()),
            ("fs", &settings::READER_SIZES[now.reader_size].to_string()),
            ("w", &settings::READER_WIDTHS[now.reader_width].to_string()),
            ("url", ""),
            ("content", &content),
            ("chrome", ""),
            ("highlights", "[]"),
        ],
    )
}

// ---- The browser side ----

impl Controller {
    /// Whether the open page can be read, and whether it is being read now.
    pub fn sync_reader_button(&self) {
        let ui = self.ui();
        let id = ui.active.get();
        let usable = self
            .active_view()
            .and_then(|v| unsafe { v.URL() }.and_then(|u| u.absoluteString()))
            .is_some_and(|u| u.to_string() != store::BLANK && address(&u.to_string()).is_some());
        let on = ui.reader.sessions.borrow().contains_key(&id);
        let button = &ui.reader.button;
        button.setHidden(!usable && !on);
        let name = if on { "book.fill" } else { "book" };
        if let Some(image) = ui::symbol(name, 11.5, ui::MEDIUM) {
            button.setImage(Some(&image));
        }
        button.setContentTintColor(Some(&*if on { ui::rgb(ui::BLUE, 1.0) } else { ui::rgb(ui::FROST, 0.55) }));
        let hint = ns(if on { "Leave Reader Mode" } else { "Reader Mode" });
        button.setToolTip(Some(&hint));
        button.setAccessibilityLabel(Some(&hint));
    }
    /// Keep each reader on top of its own tab's page, so in split view it covers only its
    /// half and shows whenever that page shows. A page that slept and woke is a new view,
    /// so the reader moves onto it.
    pub fn reader_sync(&self) {
        let ui = self.ui();
        let active = ui.active.get();
        let views = ui.views.borrow();
        for (id, session) in ui.reader.sessions.borrow().iter() {
            let Some(page) = views.get(id) else {
                session.view.setHidden(true);
                continue;
            };
            let host: &NSView = page;
            let placed = unsafe { session.view.superview() }.is_some_and(|s| std::ptr::eq(&*s, host));
            if !placed {
                session.view.removeFromSuperview();
                session.view.setFrame(host.bounds());
                host.addSubview(&session.view);
            }
            session.view.setHidden(false);
        }
        drop(views);
        if let Some(session) = ui.reader.sessions.borrow().get(&active) {
            let responder: &NSResponder = &session.view;
            ui.window.makeFirstResponder(Some(responder));
        }
    }
    /// The reading view of the tab in front, if it has one.
    pub fn front_reader(&self) -> Option<Retained<WKWebView>> {
        let ui = self.ui();
        ui.reader.sessions.borrow().get(&ui.active.get()).map(|s| s.view.clone())
    }
    pub fn reader_toggle(&self) {
        let ui = self.ui();
        let id = ui.active.get();
        if ui.reader.sessions.borrow().contains_key(&id) {
            return self.reader_off(id);
        }
        let Some(view) = self.active_view() else {
            return ui.notice.setStringValue(&ns("Open a page first"));
        };
        let url = unsafe { view.URL() }.and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default();
        if url == store::BLANK || address(&url).is_none() {
            return ui.notice.setStringValue(&ns("Reader Mode works on web pages"));
        }
        ui.notice.setStringValue(&ns("Reading\u{2026}"));
        let this = self.retain();
        let asked = view.retain();
        let done = RcBlock::new(move |value: *mut AnyObject, error: *mut NSError| {
            let json = unsafe { value.as_ref() }.and_then(|v| v.downcast_ref::<NSString>()).map(|s| s.to_string());
            if lab("FIS_DEBUG").is_some() {
                let why = unsafe { error.as_ref() }.map(|e| e.localizedDescription().to_string()).unwrap_or_default();
                let info = unsafe { error.as_ref() }.map(|e| format!("{:?}", e.userInfo())).unwrap_or_default();
                eprintln!("reader extract: {} chars, error {why} {}", json.as_ref().map_or(0, String::len), info.chars().take(600).collect::<String>());
                if let Some(j) = &json
                    && let Err(e) = serde_json::from_str::<Value>(j)
                {
                    let at = e.column().saturating_sub(1);
                    let near: String = j.chars().skip(at.saturating_sub(60)).take(120).collect();
                    eprintln!("reader json: {e} near {near:?}");
                }
            }
            this.reader_extracted(id, &asked, &url, json);
        });
        unsafe {
            view.evaluateJavaScript_inFrame_inContentWorld_completionHandler(
                &ns(EXTRACT),
                None,
                &WKContentWorld::worldWithName(&ns(EXTRACT_WORLD), self.mtm()),
                Some(&done),
            );
        }
    }
    fn reader_extracted(&self, id: i64, asked: &WKWebView, url: &str, json: Option<String>) {
        let ui = self.ui();
        let notice = |text: &str| ui.notice.setStringValue(&ns(text));
        // The page may have been closed, replaced or navigated while the script ran.
        let same = ui.views.borrow().get(&id).is_some_and(|v| std::ptr::eq(&**v, asked))
            && unsafe { asked.URL() }.and_then(|u| u.absoluteString()).is_some_and(|u| u.to_string() == url)
            && !ui.reader.sessions.borrow().contains_key(&id);
        if !same {
            return;
        }
        let Some(article) = json.as_deref().and_then(article).filter(|a| a.chars >= MIN_CHARS) else {
            // A page still loading may not have its text yet. Try again shortly, a few times.
            if unsafe { asked.isLoading() } && READ_TRIES.get() < 8 {
                READ_TRIES.set(READ_TRIES.get() + 1);
                notice("Waiting for the page to finish loading\u{2026}");
                let this = self.retain();
                let again = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| {
                    if this.ui().active.get() == id {
                        this.reader_toggle();
                    }
                });
                unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(1.5, false, &again) };
                return;
            }
            READ_TRIES.set(0);
            return notice("This page has no article to read");
        };
        READ_TRIES.set(0);
        notice("");
        let key = store::page_key(url);
        let saved = store::highlights(self.highlight_db(id), &key).unwrap_or_default();
        let html = page(&article, &key, &saved, &settings::get());
        // The reader lies over the tab's own page view, and reader_sync places it there.
        let view = self.reader_view(id, false, asked.bounds(), &html);
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        ui.reader.sessions.borrow_mut().insert(id, Session { view, url: key });
        self.reader_sync();
        self.sync_reader_button();
    }
    /// A web view for reader documents: no stored data, no content blockers, and a script
    /// world and message handler of its own. Nothing here is shared with ordinary tabs.
    fn reader_view(&self, tab: i64, all: bool, frame: NSRect, html: &str) -> Retained<WKWebView> {
        let m = self.mtm();
        unsafe {
            let config = WKWebViewConfiguration::new(m);
            config.setWebsiteDataStore(&WKWebsiteDataStore::nonPersistentDataStore(m));
            config.defaultWebpagePreferences().setAllowsContentJavaScript(true);
            let world = WKContentWorld::worldWithName(&ns(WORLD), m);
            let bridge = Bridge::new(m, tab, all);
            let controller = config.userContentController();
            controller.addScriptMessageHandler_contentWorld_name(ProtocolObject::from_ref(&*bridge), &world, &ns(HANDLER));
            let script = WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(
                WKUserScript::alloc(m),
                &ns(SCRIPT),
                WKUserScriptInjectionTime::AtDocumentEnd,
                true,
                &world,
            );
            controller.addUserScript(&script);
            let view = WKWebView::initWithFrame_configuration(WKWebView::alloc(m), frame, &config);
            view.setNavigationDelegate(Some(ProtocolObject::from_ref(&*bridge)));
            view.setAllowsBackForwardNavigationGestures(false);
            view.setUnderPageBackgroundColor(Some(&ui::rgb(theme_background(settings::get().reader_theme), 1.0)));
            view.loadHTMLString_baseURL(&ns(html), None);
            view
        }
    }
    /// The database highlights go to: memory for private tabs, the session database otherwise.
    fn highlight_db(&self, tab: i64) -> &Connection {
        if tab < 0 { &self.ui().private_highlights } else { &self.ui().db }
    }
    pub fn reader_off(&self, id: i64) {
        let ui = self.ui();
        let gone = ui.reader.sessions.borrow_mut().remove(&id);
        if let Some(session) = gone {
            unsafe {
                let world = WKContentWorld::worldWithName(&ns(WORLD), self.mtm());
                let controller = session.view.configuration().userContentController();
                controller.removeScriptMessageHandlerForName_contentWorld(&ns(HANDLER), &world);
                controller.removeAllUserScripts();
                session.view.stopLoading();
            }
            unsafe { session.view.setNavigationDelegate(None) };
            session.view.removeFromSuperview();
        }
        if id == ui.active.get() {
            self.sync_reader_button();
        }
    }
    /// A tab is closing, or its page moved on.
    pub fn reader_drop(&self, id: i64) {
        self.reader_off(id);
        // The last private tab takes its highlights with it.
        if id < 0 && !store::tabs(&self.ui().db).unwrap_or_default().iter().any(|t| t.id < 0) {
            let _ = self.ui().private_highlights.execute("DELETE FROM highlights", []);
        }
    }
    pub fn reader_message(&self, tab: i64, all: bool, text: &str, view: &WKWebView) {
        let Some(msg) = parse(text) else { return };
        let ui = self.ui();
        match (msg, all) {
            (Msg::Copy(text), _) => {
                let board = NSPasteboard::generalPasteboard();
                board.clearContents();
                board.setString_forType(&ns(&text), unsafe { NSPasteboardTypeString });
            }
            (Msg::Open(url), true) => {
                if address(&url).is_none() || url == store::BLANK {
                    return;
                }
                match store::add_in(&ui.db, ui.number, store::PERSONAL, &url) {
                    Ok(id) => {
                        self.refresh();
                        self.extension_opened(id);
                        self.show(id);
                        ui.window.makeKeyAndOrderFront(None);
                    }
                    Err(e) => eprintln!("Create tab: {e}"),
                }
            }
            (_, true) => {}
            (Msg::Exit, false) => {
                // Leaving removes the view that is delivering this message, so wait a turn.
                dispatch2::DispatchQueue::main().exec_async(move || {
                    if let Some(owner) = reader_owner(tab, false) {
                        owner.reader_off(tab);
                    }
                });
            }
            (Msg::Pref { key, value }, false) => {
                if let Err(e) = settings::set(&ui.db, key, value) {
                    eprintln!("Reader setting: {e}");
                }
            }
            (msg, false) => {
                let Some(url) = ui.reader.sessions.borrow().get(&tab).map(|s| s.url.clone()) else { return };
                let db = self.highlight_db(tab);
                match msg {
                    Msg::Add { token, quote, prefix, suffix, colour, note } => {
                        let id = store::add_highlight(db, &url, &quote, &prefix, &suffix, &colour, &note).unwrap_or_else(|e| {
                            eprintln!("Highlight write: {e}");
                            0
                        });
                        unsafe {
                            view.evaluateJavaScript_inFrame_inContentWorld_completionHandler(
                                &ns(&format!("window.fisAck&&window.fisAck({token},{id})")),
                                None,
                                &WKContentWorld::worldWithName(&ns(WORLD), self.mtm()),
                                None,
                            );
                        }
                    }
                    Msg::Update { id, colour, note } => {
                        if let Err(e) = store::update_highlight(db, &url, id, colour.as_deref(), note.as_deref()) {
                            eprintln!("Highlight write: {e}");
                        }
                    }
                    Msg::Delete { id } => {
                        if let Err(e) = store::delete_highlight(db, &url, id) {
                            eprintln!("Highlight write: {e}");
                        }
                    }
                    _ => {}
                }
                // Private tabs keep their highlights in memory only and never write a note.
                if tab >= 0 {
                    self.obsidian_write(&url);
                }
            }
        }
    }
    /// A window listing every highlight from every page. Private ones are not in it.
    pub fn reader_show_all(&self) {
        let ui = self.ui();
        let list = store::all_highlights(&ui.db).unwrap_or_default();
        let html = all_page(&list, &settings::get());
        if let Some(window) = &*ui.reader.all.borrow() {
            window.close();
        }
        let m = self.mtm();
        let frame = rect(0., 0., 640., 700.);
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(m),
                frame,
                NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Resizable | NSWindowStyleMask::Miniaturizable,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&ns("All Highlights"));
        window.setAppearance(ui::appearance().as_deref());
        window.setContentView(Some(&self.reader_view(0, true, frame, &html)));
        window.center();
        window.makeKeyAndOrderFront(None);
        *ui.reader.all.borrow_mut() = Some(window);
    }
}

#[test]
fn messages_are_checked_before_use() {
    let ok = r#"{"t":"add","token":3,"quote":"a line","prefix":"","suffix":"x","colour":"pink","note":""}"#;
    assert!(matches!(parse(ok), Some(Msg::Add { token: 3, .. })));
    // Wrong colour, extra key, missing key, wrong type, empty quote and oversized text.
    assert!(parse(&ok.replace("pink", "red")).is_none());
    assert!(parse(&ok.replace("\"note\":\"\"", "\"note\":\"\",\"extra\":1")).is_none());
    assert!(parse(&ok.replace(",\"suffix\":\"x\"", "")).is_none());
    assert!(parse(&ok.replace("\"token\":3", "\"token\":\"3\"")).is_none());
    assert!(parse(&ok.replace("a line", " ")).is_none());
    assert!(parse(&ok.replace("a line", &"q".repeat(QUOTE + 1))).is_none());
    assert!(parse(&ok.replace("a line", &"q".repeat(QUOTE))).is_some());
    let long_note = format!(r#"{{"t":"update","id":4,"note":"{}"}}"#, "n".repeat(NOTE + 1));
    assert!(parse(&long_note).is_none());
    assert_eq!(parse(r#"{"t":"update","id":4,"colour":"blue"}"#), Some(Msg::Update { id: 4, colour: Some("blue".into()), note: None }));
    assert!(parse(r#"{"t":"update","id":4}"#).is_none(), "an update changes something");
    assert!(parse(r#"{"t":"update","id":-4,"note":""}"#).is_none());
    assert_eq!(parse(r#"{"t":"delete","id":9}"#), Some(Msg::Delete { id: 9 }));
    assert_eq!(parse(r#"{"t":"pref","key":"theme","value":2}"#), Some(Msg::Pref { key: "rtheme", value: 2 }));
    assert!(parse(r#"{"t":"pref","key":"theme","value":3}"#).is_none());
    assert!(parse(r#"{"t":"pref","key":"zoom","value":1}"#).is_none());
    assert_eq!(parse(r#"{"t":"exit"}"#), Some(Msg::Exit));
    assert!(parse(r#"{"t":"exit","now":true}"#).is_none());
    assert!(parse(r#"{"t":"shell"}"#).is_none());
    assert!(parse("[1]").is_none());
    assert!(parse("not json").is_none());
}
#[test]
fn article_markup_is_escaped_and_counted() {
    let hostile = "<img src=x onerror=alert(1)> {{title}} & \"quoted\"";
    let json = serde_json::json!({
        "title": hostile, "byline": "A <b>writer</b>", "site": "example.org",
        "blocks": [
            {"k": "h2", "t": [[hostile, ""]]},
            {"k": "p", "t": [["one two ", ""], ["three", "i"], ["\nfour", "b"]]},
            {"k": "ul", "items": [[["item one", ""]], [["item two", "c"]]]},
            {"k": "pre", "x": "let a = 1 < 2;"},
            {"k": "table", "rows": [[[["a", ""]], [["b", ""]]]]},
            {"k": "script", "t": [["alert(1)", ""]]},
            {"k": "p", "t": [["x", "onclick"]]}
        ]
    })
    .to_string();
    let a = article(&json).unwrap();
    assert!(!a.html.contains("<img") && !a.html.contains("<b>"), "page markup never reaches the reader");
    assert!(a.html.contains("&lt;img src=x onerror=alert(1)&gt;"));
    assert!(a.html.contains("<em>three</em><strong><br>four</strong>"));
    assert!(a.html.contains("<li><code>item two</code></li>") && a.html.contains("let a = 1 &lt; 2;"));
    assert!(!a.html.contains("alert(1)</"), "unknown block kinds are dropped");
    assert!(a.chars > 40 && a.chars < 200);
    // A page whose text mentions a template slot gets it back unchanged.
    let doc = page(&a, "https://e.example/p?x=\"1\"", &[], &settings::Settings::default());
    assert!(doc.contains("{{title}} &amp;"));
    assert!(doc.contains("data-url=\"https://e.example/p?x=&quot;1&quot;\""));
    assert!(!doc.contains("{{content}}") && !doc.contains("{{chrome}}"));
    assert!(article("{\"title\":\"t\"}").is_none() && article("nonsense").is_none());
}
#[test]
fn saved_highlights_cannot_break_out_of_their_script_block() {
    let h = store::Highlight { id: 1, url: "u".into(), quote: "</script><script>alert(1)</script>".into(), prefix: String::new(), suffix: String::new(), colour: "green".into(), note: "<!--".into() };
    let json = highlights_json(&[h]);
    assert!(!json.contains('<'));
    let back: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(back[0]["quote"], "</script><script>alert(1)</script>");
}
#[test]
fn reading_time_rounds_up_and_counts_wide_characters() {
    assert_eq!(minutes("a few words"), 1);
    assert_eq!(minutes(&"word ".repeat(460)), 2);
    assert_eq!(minutes(&"\u{6c49}".repeat(401)), 2);
}
#[test]
fn highlights_page_groups_by_address() {
    let one = |id, url: &str, colour: &str| store::Highlight { id, url: url.into(), quote: format!("quote {id}"), prefix: String::new(), suffix: String::new(), colour: colour.into(), note: String::new() };
    let doc = all_page(&[one(1, "https://a.example/", "pink"), one(2, "https://a.example/", "bad"), one(3, "https://b.example/", "blue")], &settings::Settings::default());
    assert_eq!(doc.matches("<section").count(), 2);
    assert!(doc.contains("item pink") && doc.contains("item yellow") && doc.contains("item blue"));
}
