#![recursion_limit = "512"]
#![allow(unused_unsafe)]
mod addons;
mod agent;
mod autofill;
mod books;
mod bench;
mod daily;
mod extensions;
mod files;
mod icons;
mod import;
mod library;
mod lists;
mod menu;
mod panels;
mod pond;
mod pressure;
mod capped;
mod obsidian;
mod prefs;
mod profiles;
mod privacy;
mod probe;
mod reader;
mod scan;
mod settings;
mod shield;
mod sites;
mod split;
mod store;
mod ui;
mod windows;
use block2::RcBlock;
use objc2::{
    Message,
    AnyThread, DefinedClass, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, ProtocolObject},
    sel,
};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_web_kit::*;
use rusqlite::{Connection, params};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
    time::{Duration, Instant},
};

fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}
fn ns(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}
/// Measurement and debugging switches, read from the environment. They exist only in
/// builds made with the `lab` feature, so a released copy cannot be steered by whoever
/// controls its environment.
fn lab(name: &str) -> Option<String> {
    if cfg!(feature = "lab") { std::env::var(name).ok() } else { None }
}
fn pump() {
    objc2::rc::autoreleasepool(|_| {
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.01))
    });
}

// A fixture-sized rule set. Navigation stays disabled until compilation succeeds.
fn rules(m: MainThreadMarker) -> Result<Retained<WKContentRuleList>, String> {
    compile(m, "fis-v1", include_str!("rules.json"))
}
thread_local! {
    /// Every browser window's controller, in the order the windows opened. A closed
    /// window's controller stays here, marked gone, so controls that still name it as
    /// their target stay valid.
    static WINDOWS: RefCell<Vec<Retained<Controller>>> = const { RefCell::new(Vec::new()) };
    /// The number of the window most recently made key.
    static FRONT: Cell<i64> = const { Cell::new(0) };
    /// Set once fis starts quitting, however the quit arrived (menu, Dock, logout or
    /// an Apple Event). Windows that close after this keep their tabs for next launch.
    static QUITTING: Cell<bool> = const { Cell::new(false) };
}
fn quitting() -> bool {
    QUITTING.get()
}
/// The open browser windows.
fn windows() -> Vec<Retained<Controller>> {
    WINDOWS.with_borrow(|all| all.iter().filter(|c| !c.ui().gone.get()).cloned().collect())
}
/// The browser window in front. Commands that come from outside a window go here.
fn front() -> Option<Retained<Controller>> {
    let open = windows();
    let number = FRONT.get();
    open.iter()
        .find(|c| c.ui().window.isKeyWindow())
        .or_else(|| open.iter().find(|c| c.ui().number == number))
        .or(open.first())
        .cloned()
}
/// The open window that holds a tab.
fn owner_of(id: i64) -> Option<Retained<Controller>> {
    let open = windows();
    let number = store::window_of(&open.first()?.ui().db, id)?;
    open.into_iter().find(|c| c.ui().number == number)
}
/// Run something against every browser window from a main-queue callback.
fn with_app(act: impl Fn(&Controller)) {
    for window in windows() {
        act(&window);
    }
}
thread_local! {
    static SHIELDS: RefCell<Option<Retained<WKContentRuleList>>> = const { RefCell::new(None) };
}
/// Compile the tracker list. Every page created afterwards carries it.
fn raise_shields(m: MainThreadMarker) -> Result<(), String> {
    let list = compile(m, "fis-trackers-v1", &privacy::tracker_rules())?;
    SHIELDS.set(Some(list));
    Ok(())
}
fn compile(m: MainThreadMarker, name: &str, source: &str) -> Result<Retained<WKContentRuleList>, String> {
    let result = Rc::new(OnceCell::new());
    let slot = result.clone();
    let cb = RcBlock::new(move |list: *mut WKContentRuleList, _: *mut NSError| {
        let _ = slot.set(unsafe { Retained::retain(list) });
    });
    unsafe {
        WKContentRuleListStore::defaultStore(m)
            .ok_or("Missing WebKit rule store")?
            .compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
                Some(&ns(name)),
                Some(&ns(source)),
                Some(&cb),
            )
    };
    let until = Instant::now() + Duration::from_secs(15);
    while result.get().is_none() && Instant::now() < until {
        pump();
    }
    result
        .get()
        .cloned()
        .flatten()
        .ok_or("Native blocker compilation failed or timed out".into())
}
thread_local! {
    // Profiles live for the entire browsing session, including intervals with zero live pages.
    static PROFILES: RefCell<HashMap<String,Retained<WKWebsiteDataStore>>> = RefCell::new(HashMap::new());
}
fn profile_store(m: MainThreadMarker, profile: &str) -> Retained<WKWebsiteDataStore> {
    PROFILES.with_borrow_mut(|stores| {
        stores
            .entry(profile.to_owned())
            .or_insert_with(|| {
                // FIS_EPHEMERAL keeps every profile's website data in memory, so a test
                // starts with no cookies and leaves none behind.
                if profile == store::PRIVATE || lab("FIS_EPHEMERAL").is_some() {
                    return unsafe { WKWebsiteDataStore::nonPersistentDataStore(m) };
                }
                let identifier = NSUUID::initWithUUIDString(NSUUID::alloc(), &ns(profile))
                    .expect("valid profile UUID");
                unsafe { WKWebsiteDataStore::dataStoreForIdentifier(&identifier, m) }
            })
            .clone()
    })
}
fn webview(
    m: MainThreadMarker,
    profile: &str,
    rule: &WKContentRuleList,
    frame: NSRect,
) -> Retained<WKWebView> {
    unsafe {
        let config = WKWebViewConfiguration::new(m);
        config.setWebsiteDataStore(&profile_store(m, profile));
        config.userContentController().addContentRuleList(rule);
        let chosen = settings::get();
        // Blocklists are attached per page by `arm`, once its site is known.

        extensions::CONTROLLERS.with_borrow(|all| {
            if let Some(controller) = all.get(profile) {
                config.setWebExtensionController(Some(controller));
            }
        });
        // WebKit's tracking prevention and storage partitioning are on by default.
        // These make the remaining protections explicit.
        config.setUpgradeKnownHostsToHTTPS(chosen.https);
        // Hidden tabs do less work. Sound needs a click, as in Safari.
        config.preferences().setInactiveSchedulingPolicy(match chosen.background {
            0 => WKInactiveSchedulingPolicy::None,
            2 => WKInactiveSchedulingPolicy::Suspend,
            _ => WKInactiveSchedulingPolicy::Throttle,
        });
        // Video waits for a click too, unless the user lets it play on its own: muted
        // autoplay video is most of what news and video sites spend in memory and CPU.
        config.setMediaTypesRequiringUserActionForPlayback(if chosen.autoplay { WKAudiovisualMediaTypes::Audio } else { WKAudiovisualMediaTypes::All });
        // Global Privacy Control, as pages read it. The header is added in `request`.
        if chosen.gpc {
            let signal = WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
                WKUserScript::alloc(m),
                &ns("try{Object.defineProperty(Navigator.prototype,'globalPrivacyControl',{get:()=>true,configurable:true})}catch(e){}"),
                WKUserScriptInjectionTime::AtDocumentStart,
                false,
            );
            config.userContentController().addUserScript(&signal);
        }
        // Balanced and Private make canvas, WebGL and audio read-backs differ per site
        // and per launch. The key is random and never stored.
        if chosen.mode >= 1 && lab("FIS_NO_MASK").is_none() {
            use std::hash::{BuildHasher, Hasher};
            static KEY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
            let key = KEY.get_or_init(|| {
                let state = std::collections::hash_map::RandomState::new();
                format!("{:016x}{:016x}", state.build_hasher().finish(), state.hash_one(1u8))
            });
            let mask = WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
                WKUserScript::alloc(m),
                &ns(&include_str!("mask.js").replace("__FIS_KEY__", key).replace("__FIS_MODE__", &chosen.mode.to_string()).replace("__FIS_SKIP__", &lab("FIS_MASK_SKIP").unwrap_or_default().replace(|c: char| !(c.is_ascii_lowercase() || c == ','), ""))),
                WKUserScriptInjectionTime::AtDocumentStart,
                false,
            );
            config.userContentController().addUserScript(&mask);
        }
        // Private tabs can run in Lockdown Mode, which removes much of what sites measure.
        if chosen.strict || (profile == store::PRIVATE && chosen.lockdown) {
            config.defaultWebpagePreferences().setLockdownModeEnabled(true);
        }
        config.defaultWebpagePreferences().setAllowsContentJavaScript(chosen.javascript);
        config.preferences().setElementFullscreenEnabled(true);
        config.preferences().setMinimumFontSize(settings::FONTS[chosen.font].1);
        if chosen.inspector {
            // The in-app inspector has no public switch. This is WebKit's long-standing
            // preference key, used only when the developer setting is on.
            let on = NSNumber::new_bool(true);
            let _: () = msg_send![&*config.preferences(), setValue: &*on, forKey: &*ns("developerExtrasEnabled")];
        }
        config.preferences().setFraudulentWebsiteWarningEnabled(true);
        config.preferences().setJavaScriptCanOpenWindowsAutomatically(false);
        // Sites sniff for Safari. Matching it also keeps the browser from standing out.
        config.setApplicationNameForUserAgent(Some(&ns(&agent())));
        let view = WKWebView::initWithFrame_configuration(WKWebView::alloc(m), frame, &config);
        view.setAllowsBackForwardNavigationGestures(true);
        view.setAllowsMagnification(true);
        view.setInspectable(chosen.inspector);
        let identity = settings::AGENTS[chosen.agent].1;
        if !identity.is_empty() {
            view.setCustomUserAgent(Some(&ns(identity)));
        }
        view
    }
}
/// A request for a page fis itself starts. It carries the Global Privacy Control header
/// when that setting is on. Requests a page starts on its own do not pass through here.
fn request(url: &NSURL) -> Retained<NSURLRequest> {
    if !settings::get().gpc {
        return NSURLRequest::requestWithURL(url);
    }
    let asked = NSMutableURLRequest::requestWithURL(url);
    asked.setValue_forHTTPHeaderField(Some(&ns("1")), &ns("Sec-GPC"));
    Retained::into_super(asked)
}
fn address(s: &str) -> Option<Retained<NSURL>> {
    let u = NSURL::URLWithString(&ns(s))?;
    if s == "about:blank" {
        return Some(u);
    }
    let scheme = u.scheme()?.to_string();
    let host = u.host()?.to_string();
    ((!host.is_empty())
        && (scheme == "https"
            || (scheme == "http" && matches!(host.as_str(), "127.0.0.1" | "localhost")))
        && u.user().is_none()
        && u.password().is_none())
    .then_some(u)
}
/// Appended to WebKit's user agent so pages and extensions see Safari. Safari's version
/// follows macOS (26.4 on macOS 26.4), so it is taken from the system rather than fixed,
/// which would make fis one of very few browsers claiming an old Safari.
fn agent() -> String {
    let v = NSProcessInfo::processInfo().operatingSystemVersion();
    let (major, minor) = if v.majorVersion >= 26 { (v.majorVersion, v.minorVersion) } else { (26, 0) };
    format!("Version/{major}.{minor} Safari/605.1.15")
}
const SIDEBAR: f64 = 264.;
enum Pick {
    Tab(i64),
    Go(String),
}
struct Hit {
    /// The site the row leads to, for its logo. Empty for a search.
    host: String,
    title: String,
    detail: &'static str,
    pick: Pick,
}
fn encode(query: &str) -> String {
    query
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}
/// Turn what was typed into a destination: a full address, a bare host upgraded to
/// HTTPS, a loopback development server, or otherwise a web search.
fn resolve(input: &str) -> Option<Retained<NSURL>> {
    let s = input.trim();
    if s.is_empty() || s == store::BLANK {
        return None;
    }
    if let Some(rest) = s.strip_prefix("http://") {
        return address(s).or_else(|| address(&format!("https://{rest}")));
    }
    if s.starts_with("https://") {
        if let Some(u) = address(s) {
            return Some(u);
        }
    } else if !s.contains(char::is_whitespace) {
        let authority = s.split(['/', '?', '#']).next().unwrap_or("");
        let name = authority.split(':').next().unwrap_or("");
        let found = if matches!(name, "localhost" | "127.0.0.1") {
            address(&format!("http://{s}"))
        } else if name.contains('.') && !name.starts_with('.') && !name.ends_with('.') {
            address(&format!("https://{s}"))
        } else {
            None
        };
        if found.is_some() {
            return found;
        }
    }
    address(&format!("{}{}", settings::ENGINES[settings::get().search].1, encode(s)))
}
fn host_of(url: &str) -> String {
    NSURL::URLWithString(&ns(url))
        .and_then(|u| u.host())
        .map(|h| h.to_string().trim_start_matches("www.").to_owned())
        .unwrap_or_default()
}
/// A page's origin as remembered permissions are keyed: scheme, host and any port, so
/// http and https, and different ports on one host, never share an answer.
fn origin_of(url: &str) -> String {
    NSURL::URLWithString(&ns(url))
        .and_then(|u| {
            let scheme = u.scheme()?.to_string().to_lowercase();
            let host = u.host()?.to_string().to_lowercase();
            Some(match u.port() {
                Some(port) => format!("{scheme}://{host}:{}", port.integerValue()),
                None => format!("{scheme}://{host}"),
            })
        })
        .unwrap_or_default()
}
/// The origin WebKit names in a permission request, in the form `origin_of` gives.
fn security_origin(origin: &WKSecurityOrigin) -> String {
    let (scheme, host, port) = unsafe { (origin.protocol().to_string(), origin.host().to_string(), origin.port()) };
    let base = format!("{}://{}", scheme.to_lowercase(), host.to_lowercase());
    if port > 0 { format!("{base}:{port}") } else { base }
}
fn profile_name(profile: &str) -> String {
    match profile {
        store::PRIVATE => "Private".into(),
        other => store::profile_label(other).unwrap_or_else(|| match other {
            store::PERSONAL => "Personal".into(),
            store::WORK => "Work".into(),
            _ => format!("Profile {}", &other[..other.len().min(4)]),
        }),
    }
}
/// A free path in the Downloads folder for a file name suggested by a site.
fn download_path(suggested: &str) -> std::path::PathBuf {
    let folder = std::path::PathBuf::from(NSHomeDirectory().to_string()).join("Downloads");
    let name = std::path::Path::new(suggested)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.'))
        .unwrap_or_else(|| "download".into());
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem.to_owned(), format!(".{extension}")),
        _ => (name.clone(), String::new()),
    };
    (1..)
        .map(|n| if n == 1 { folder.join(&name) } else { folder.join(format!("{stem} {n}{extension}")) })
        .find(|p| !p.exists())
        .unwrap_or_else(|| folder.join(&name))
}
fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
fn tag_of(sender: &AnyObject) -> isize {
    unsafe { msg_send![sender, tag] }
}
/// State every window shares: the session database, the compiled rules, extensions,
/// downloads, favourites and the windows that are not browser windows.
struct Shared {
    db: Connection,
    rule: Retained<WKContentRuleList>,
    closed: RefCell<Vec<(String, String)>>,
    hosts: RefCell<HashMap<String, extensions::Host>>,
    extensions: RefCell<Vec<extensions::Installed>>,
    extension_tabs: RefCell<HashMap<i64, Retained<extensions::ExtTab>>>,
    quitting: Cell<bool>,
    split: split::Split,
    /// Whether the Privacy panel shows every blocklist or just the summary line.
    lists_open: Cell<bool>,
    downloads: RefCell<Vec<daily::Download>>,
    /// Sites where blocking is switched off.
    exempt: RefCell<HashSet<String>>,
    autofill_open: Cell<bool>,
    pins: RefCell<Vec<(i64, String, String)>>,
    fav_menu: Retained<NSMenu>,
    extension_menu: Retained<NSMenu>,
    library: RefCell<Option<library::Library>>,
    aux: RefCell<Vec<Retained<NSWindow>>>,
    /// Highlights from private tabs, in any window. In memory, gone when the last private tab closes.
    private_highlights: Connection,
}
fn shared(m: MainThreadMarker, db: Connection, rule: Retained<WKContentRuleList>) -> Shared {
    let exempt: HashSet<String> = store::exceptions(&db).unwrap_or_default().into_iter().collect();
    Shared {
        db,
        rule,
        closed: Default::default(),
        hosts: Default::default(),
        extensions: Default::default(),
        extension_tabs: Default::default(),
        quitting: Cell::new(false),
        split: Default::default(),
        lists_open: Cell::new(false),
        downloads: Default::default(),
        exempt: RefCell::new(exempt),
        autofill_open: Cell::new(false),
        pins: Default::default(),
        fav_menu: NSMenu::initWithTitle(NSMenu::alloc(m), &ns("Favourites")),
        extension_menu: NSMenu::initWithTitle(NSMenu::alloc(m), &ns("Extensions")),
        library: Default::default(),
        aux: Default::default(),
        private_highlights: {
            let private = Connection::open_in_memory().expect("in-memory database");
            store::init_highlights(&private).expect("highlights table");
            private
        },
    }
}
/// One browser window: its sidebar, card, live pages and panels.
struct Ui {
    shared: Rc<Shared>,
    /// The window's number in the session database.
    number: i64,
    /// Set once the window has closed.
    gone: Cell<bool>,
    /// On screen already; `reveal` does its work once.
    revealed: Cell<bool>,
    /// What extensions see of this window, one per profile.
    ext_windows: RefCell<HashMap<String, Retained<extensions::ExtWindow>>>,
    window: Retained<NSWindow>,
    root: Retained<NSView>,
    entry: Retained<NSTextField>,
    active: Cell<i64>,
    views: RefCell<HashMap<i64, Retained<WKWebView>>>,
    ids: RefCell<Vec<i64>>,
    sidebar: Retained<NSView>,
    card: Retained<NSView>,
    home: Retained<NSView>,
    home_pill: Retained<NSView>,
    home_entry: Retained<NSTextField>,
    home_go: Retained<ui::Row>,
    /// The new-tab scene, alive only while a new tab is on screen.
    scene: RefCell<Option<Retained<WKWebView>>>,
    scene_still: Cell<bool>,
    water: Retained<NSTextField>,
    /// One label per fish, in the pond's own order.
    sprites: RefCell<Vec<Retained<NSTextField>>>,
    mono: Retained<NSFont>,
    glyph: (f64, f64),
    pond: RefCell<Option<pond::Pond>>,
    timer: RefCell<Option<Retained<NSTimer>>>,
    palette: Retained<NSView>,
    palette_input: Retained<NSTextField>,
    hits: RefCell<Vec<Hit>>,
    hit_rows: RefCell<Vec<Retained<ui::Row>>>,
    pick: Cell<usize>,
    star: Retained<NSButton>,
    reader: reader::Reader,
    downloads_panel: Retained<NSView>,
    downloads_button: Retained<NSButton>,
    footer: Retained<NSView>,
    /// The palette was opened by typing in the address field.
    palette_typed: Cell<bool>,
    suggesting: Cell<bool>,
    /// Whether each live page currently carries the blocklists.
    armed: RefCell<HashMap<i64, bool>>,
    privacy: Retained<NSView>,
    privacy_button: Retained<NSButton>,
    addons: Retained<NSView>,
    addons_button: Retained<NSButton>,
    pins_box: Retained<NSView>,
    fresh: Retained<ui::Row>,
    progress: Retained<NSView>,
    last_used: RefCell<HashMap<i64, Instant>>,
    states: RefCell<HashMap<i64, Retained<AnyObject>>>,
    find: Retained<NSView>,
    find_input: Retained<NSTextField>,
    scroll: Retained<NSScrollView>,
    list: Retained<NSView>,
    rows: RefCell<HashMap<i64, Retained<ui::Row>>>,
    blank: RefCell<HashSet<i64>>,
    groups: RefCell<Vec<String>>,
    collapsed: RefCell<HashSet<String>>,
    status: Retained<NSTextField>,
    notice: Retained<NSTextField>,
    sleep: Retained<NSButton>,
    back: Retained<NSButton>,
    forward: Retained<NSButton>,
    sidebar_hidden: Cell<bool>,
}
impl std::ops::Deref for Ui {
    type Target = Shared;
    fn deref(&self) -> &Shared {
        &self.shared
    }
}
define_class!(
    #[unsafe(super=NSObject)]
    #[thread_kind=MainThreadOnly]
    #[ivars=OnceCell<Ui>]
    struct Controller;
    unsafe impl NSObjectProtocol for Controller {}
    unsafe impl NSApplicationDelegate for Controller {
        // Every route to quitting passes here, so the quit setting is applied and no
        // window closing on the way out takes its tabs with it.
        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _: &NSApplication) -> NSApplicationTerminateReply {
            QUITTING.set(true);
            if self.ivars().get().is_some() {
                front().unwrap_or_else(|| self.retain()).before_quit();
            }
            NSApplicationTerminateReply::TerminateNow
        }
        // Links from Mail, Messages and other apps, when fis is the default browser.
        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _: &NSApplication, urls: &NSArray<NSURL>) {
            if self.ivars().get().is_none() {
                return;
            }
            let here = front().unwrap_or_else(|| self.retain());
            for url in urls.iter() {
                if let Some(text) = url.absoluteString() {
                    here.open_external(&text.to_string());
                }
            }
        }
    }
    unsafe impl NSWindowDelegate for Controller {
        #[unsafe(method(windowWillClose:))]
        fn closed(&self,_:&NSNotification){ if self.ivars().get().is_some() { self.window_closed(); } }
        #[unsafe(method(windowDidBecomeKey:))]
        fn focused(&self,_:&NSNotification){ if self.ivars().get().is_some() { self.window_focused(); } }
        #[unsafe(method(windowDidResize:))]
        fn resized(&self,_:&NSNotification){ if self.ivars().get().is_some() { self.layout(); } }
        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn occluded(&self,_:&NSNotification){ if self.ivars().get().is_some() { self.animate(); } }
    }
    unsafe impl NSControlTextEditingDelegate for Controller {
        #[unsafe(method(controlTextDidChange:))]
        fn typed(&self, note: &NSNotification) {
            if self.is_palette(note) {
                self.fill_palette();
            } else if self.is_library_search(note) {
                self.fill_library();
            } else if self.is_field(note, &self.ui().entry) {
                self.suggest();
            }
        }
        #[unsafe(method(controlTextDidEndEditing:))]
        fn ended(&self, note: &NSNotification) {
            if self.is_palette(note) {
                self.ui().palette.setHidden(true);
            } else if self.is_field(note, &self.ui().find_input) {
                self.ui().find.setHidden(true);
            }
        }
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn command(&self, control: &NSControl, _: &NSTextView, command: objc2::runtime::Sel) -> objc2::runtime::Bool {
            let ui = self.ui();
            if std::ptr::eq(control, &**ui.find_input as &NSControl) {
                if command == sel!(cancelOperation:) {
                    ui.find.setHidden(true);
                    self.close_palette();
                    return true.into();
                }
                return false.into();
            }
            if !std::ptr::eq(control, &**ui.palette_input as &NSControl) {
                return false.into();
            }
            let count = ui.hits.borrow().len().max(1);
            if command == sel!(moveDown:) {
                ui.pick.set((ui.pick.get() + 1) % count);
            } else if command == sel!(moveUp:) {
                ui.pick.set((ui.pick.get() + count - 1) % count);
            } else if command == sel!(cancelOperation:) {
                self.close_palette();
                return true.into();
            } else {
                return false.into();
            }
            self.mark_pick();
            true.into()
        }
    }
    unsafe impl NSTextFieldDelegate for Controller {}
    unsafe impl WKWebExtensionControllerDelegate for Controller {
        #[unsafe(method_id(webExtensionController:openWindowsForExtensionContext:))]
        unsafe fn extension_windows(&self, host: &WKWebExtensionController, _: &WKWebExtensionContext) -> Retained<NSArray<ProtocolObject<dyn WKWebExtensionWindow>>> {
            self.ext_windows(host)
        }
        #[unsafe(method_id(webExtensionController:focusedWindowForExtensionContext:))]
        unsafe fn extension_focused(&self, host: &WKWebExtensionController, _: &WKWebExtensionContext) -> Option<Retained<ProtocolObject<dyn WKWebExtensionWindow>>> {
            self.ext_focused(host)
        }
        #[unsafe(method(webExtensionController:openNewTabUsingConfiguration:forExtensionContext:completionHandler:))]
        unsafe fn extension_new_tab(
            &self,
            host: &WKWebExtensionController,
            wanted: &WKWebExtensionTabConfiguration,
            _: &WKWebExtensionContext,
            done: &block2::DynBlock<dyn Fn(*mut ProtocolObject<dyn WKWebExtensionTab>, *mut NSError)>,
        ) {
            let here = front().unwrap_or_else(|| self.retain());
            let tab = here.ext_open_tab(host, unsafe { wanted.url() }, unsafe { wanted.shouldBeActive() });
            let pointer = tab.as_ref().map_or(std::ptr::null_mut(), |t| Retained::as_ptr(t) as *mut _);
            done.call((pointer, std::ptr::null_mut()));
        }
        // Extensions that ask for their own window get tabs in the profile's window.
        #[unsafe(method(webExtensionController:openNewWindowUsingConfiguration:forExtensionContext:completionHandler:))]
        unsafe fn extension_new_window(
            &self,
            host: &WKWebExtensionController,
            wanted: &WKWebExtensionWindowConfiguration,
            _: &WKWebExtensionContext,
            done: &block2::DynBlock<dyn Fn(*mut ProtocolObject<dyn WKWebExtensionWindow>, *mut NSError)>,
        ) {
            let here = front().unwrap_or_else(|| self.retain());
            for url in unsafe { wanted.tabURLs() }.iter() {
                here.ext_open_tab(host, Some(url), true);
            }
            let window = self.ext_focused(host);
            let pointer = window.as_ref().map_or(std::ptr::null_mut(), |w| Retained::as_ptr(w) as *mut _);
            done.call((pointer, std::ptr::null_mut()));
        }
        // No companion app can be reached. Saying so at once lets the extension run on its own.
        #[unsafe(method(webExtensionController:connectUsingMessagePort:forExtensionContext:completionHandler:))]
        unsafe fn extension_port(&self, _: &WKWebExtensionController, port: &WKWebExtensionMessagePort, _: &WKWebExtensionContext, done: &block2::DynBlock<dyn Fn(*mut NSError)>) {
            extensions::trace(|| format!("companion port to {:?} refused", unsafe { port.applicationIdentifier() }.map(|a| a.to_string())));
            let refusal = unsafe { NSError::errorWithDomain_code_userInfo(&ns("FisExtensionHost"), 2, None) };
            done.call((Retained::as_ptr(&refusal) as *mut NSError,));
        }
        #[unsafe(method(webExtensionController:openOptionsPageForExtensionContext:completionHandler:))]
        unsafe fn extension_options(&self, host: &WKWebExtensionController, context: &WKWebExtensionContext, done: &block2::DynBlock<dyn Fn(*mut NSError)>) {
            front().unwrap_or_else(|| self.retain()).ext_open_tab(host, unsafe { context.optionsPageURL() }, true);
            done.call((std::ptr::null_mut(),));
        }
        #[unsafe(method(webExtensionController:promptForPermissions:inTab:forExtensionContext:completionHandler:))]
        unsafe fn extension_permissions(
            &self,
            _: &WKWebExtensionController,
            wanted: &NSSet<WKWebExtensionPermission>,
            _: Option<&ProtocolObject<dyn WKWebExtensionTab>>,
            context: &WKWebExtensionContext,
            done: &block2::DynBlock<dyn Fn(std::ptr::NonNull<NSSet<WKWebExtensionPermission>>, *mut NSDate)>,
        ) {
            let names = Controller::strings_of(wanted, |p| p.to_string());
            let none = NSSet::<WKWebExtensionPermission>::new();
            let granted = if self.ext_allow(context, "Permissions", &names) { wanted } else { &*none };
            done.call((std::ptr::NonNull::from(granted), std::ptr::null_mut()));
        }
        #[unsafe(method(webExtensionController:promptForPermissionMatchPatterns:inTab:forExtensionContext:completionHandler:))]
        unsafe fn extension_sites(
            &self,
            _: &WKWebExtensionController,
            wanted: &NSSet<WKWebExtensionMatchPattern>,
            _: Option<&ProtocolObject<dyn WKWebExtensionTab>>,
            context: &WKWebExtensionContext,
            done: &block2::DynBlock<dyn Fn(std::ptr::NonNull<NSSet<WKWebExtensionMatchPattern>>, *mut NSDate)>,
        ) {
            let names = Controller::strings_of(wanted, |p| unsafe { p.string() }.to_string());
            let none = NSSet::<WKWebExtensionMatchPattern>::new();
            let granted = if self.ext_allow(context, "Read and change pages on", &names) { wanted } else { &*none };
            done.call((std::ptr::NonNull::from(granted), std::ptr::null_mut()));
        }
        #[unsafe(method(webExtensionController:promptForPermissionToAccessURLs:inTab:forExtensionContext:completionHandler:))]
        unsafe fn extension_urls(
            &self,
            _: &WKWebExtensionController,
            wanted: &NSSet<NSURL>,
            _: Option<&ProtocolObject<dyn WKWebExtensionTab>>,
            context: &WKWebExtensionContext,
            done: &block2::DynBlock<dyn Fn(std::ptr::NonNull<NSSet<NSURL>>, *mut NSDate)>,
        ) {
            let names = Controller::strings_of(wanted, |u| u.absoluteString().map(|s| s.to_string()).unwrap_or_default());
            let none = NSSet::<NSURL>::new();
            let granted = if self.ext_allow(context, "Read and change", &names) { wanted } else { &*none };
            done.call((std::ptr::NonNull::from(granted), std::ptr::null_mut()));
        }
        #[unsafe(method(webExtensionController:presentPopupForAction:forExtensionContext:completionHandler:))]
        unsafe fn extension_popup(&self, _: &WKWebExtensionController, action: &WKWebExtensionAction, context: &WKWebExtensionContext, done: &block2::DynBlock<dyn Fn(*mut NSError)>) {
            front().unwrap_or_else(|| self.retain()).ext_popup(action, context);
            done.call((std::ptr::null_mut(),));
        }
        #[unsafe(method(webExtensionController:sendMessage:toApplicationWithIdentifier:forExtensionContext:replyHandler:))]
        unsafe fn extension_native(&self, _: &WKWebExtensionController, message: &AnyObject, app: Option<&NSString>, context: &WKWebExtensionContext, reply: &block2::DynBlock<dyn Fn(*mut AnyObject, *mut NSError)>) {
            self.ext_companion(app, message, context, reply);
        }
    }
    unsafe impl WKDownloadDelegate for Controller {
        #[unsafe(method(download:decideDestinationUsingResponse:suggestedFilename:completionHandler:))]
        unsafe fn destination(
            &self,
            task: &WKDownload,
            _: &NSURLResponse,
            suggested: &NSString,
            done: &block2::DynBlock<dyn Fn(*mut NSURL)>,
        ) {
            // A site may start downloads only after the user says so once.
            let page = unsafe { task.webView() }
                .and_then(|v| unsafe { v.URL() })
                .and_then(|u| u.absoluteString())
                .map(|u| u.to_string())
                .unwrap_or_default();
            let host = host_of(&page);
            if !host.is_empty()
                && !self.permit(
                    &origin_of(&page),
                    "download",
                    &format!("Allow {host} to download files?"),
                    &format!("It wants to save \u{201c}{suggested}\u{201d} to your Mac."),
                )
            {
                return done.call((std::ptr::null_mut(),));
            }
            let mut path = download_path(&suggested.to_string());
            if settings::get().ask_save {
                let panel = NSSavePanel::savePanel(self.mtm());
                panel.setNameFieldStringValue(&ns(&path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                if panel.runModal() != NSModalResponseOK {
                    // No place chosen, so no download.
                    return done.call((std::ptr::null_mut(),));
                }
                match panel.URL().and_then(|u| u.path()) {
                    Some(chosen) => path = std::path::PathBuf::from(chosen.to_string()),
                    None => return done.call((std::ptr::null_mut(),)),
                }
            }
            let url = NSURL::fileURLWithPath(&ns(&path.to_string_lossy()));
            done.call((Retained::as_ptr(&url) as *mut NSURL,));
            self.download_started(task, path);
        }
        #[unsafe(method(downloadDidFinish:))]
        unsafe fn downloaded(&self, task: &WKDownload) {
            self.download_ended(task, None);
        }
        #[unsafe(method(download:didFailWithError:resumeData:))]
        unsafe fn download_failed(&self, task: &WKDownload, error: &NSError, _: Option<&NSData>) {
            self.download_ended(task, Some(error.localizedDescription().to_string()));
        }
    }
    unsafe impl WKNavigationDelegate for Controller {
        #[unsafe(method(webView:didCommitNavigation:))]
        unsafe fn committed(&self, view: &WKWebView, _: Option<&WKNavigation>) {
            self.record_commit(view);
        }
        #[unsafe(method(webView:didFinishNavigation:))]
        unsafe fn finished(&self, view: &WKWebView, _: Option<&WKNavigation>) {
            self.record_title(view);
            self.sync_progress();
            self.find_icon(view);
        }
        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        unsafe fn failed(&self, view: &WKWebView, _: Option<&WKNavigation>, error: &NSError) {
            self.explain_failure(view, error);
        }
        // Sites that ask with HTTP authentication get a sign-in sheet. The credential is
        // kept for the session only.
        #[unsafe(method(webView:didReceiveAuthenticationChallenge:completionHandler:))]
        unsafe fn challenged(
            &self,
            _: &WKWebView,
            challenge: &NSURLAuthenticationChallenge,
            done: &block2::DynBlock<dyn Fn(NSURLSessionAuthChallengeDisposition, *mut NSURLCredential)>,
        ) {
            let space = challenge.protectionSpace();
            let method = space.authenticationMethod().to_string();
            if method != "NSURLAuthenticationMethodHTTPBasic" && method != "NSURLAuthenticationMethodHTTPDigest" {
                return done.call((NSURLSessionAuthChallengeDisposition::PerformDefaultHandling, std::ptr::null_mut()));
            }
            let realm = space.realm().map(|r| r.to_string()).unwrap_or_default();
            let answer = if challenge.previousFailureCount() > 2 { None } else { self.ask_login(&space.host().to_string(), &realm) };
            match answer {
                Some((user, secret)) => {
                    let credential = NSURLCredential::credentialWithUser_password_persistence(&ns(&user), &ns(&secret), NSURLCredentialPersistence::ForSession);
                    done.call((NSURLSessionAuthChallengeDisposition::UseCredential, Retained::as_ptr(&credential) as *mut NSURLCredential));
                }
                None => done.call((NSURLSessionAuthChallengeDisposition::CancelAuthenticationChallenge, std::ptr::null_mut())),
            }
        }
        // A crashed page is reloaded in place.
        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        unsafe fn crashed(&self, view: &WKWebView) {
            unsafe { view.reload() };
        }
        // Followed links lose their click-tracking parameters before the request is made.
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        unsafe fn decide_action(
            &self,
            view: &WKWebView,
            action: &WKNavigationAction,
            decide: &block2::DynBlock<dyn Fn(WKNavigationActionPolicy)>,
        ) {
            if unsafe { action.shouldPerformDownload() } {
                return decide.call((WKNavigationActionPolicy::Download,));
            }
            // Command-click opens the link in a background tab.
            if unsafe { action.navigationType() } == WKNavigationType::LinkActivated
                && unsafe { action.modifierFlags() }.contains(NSEventModifierFlags::Command)
                && let Some(url) = unsafe { action.request().URL() }.and_then(|u| u.absoluteString())
            {
                decide.call((WKNavigationActionPolicy::Cancel,));
                let clean = privacy::strip_tracking(&url.to_string()).filter(|_| settings::get().strip);
                return self.open_beside(view, &clean.unwrap_or_else(|| url.to_string()), false);
            }
            let main = unsafe { action.targetFrame() }.is_some_and(|f| unsafe { f.isMainFrame() });
            // An address with a name before an @ is a common way to dress one site up as
            // another. No page is opened from one.
            if main && unsafe { action.request().URL() }.is_some_and(|u| u.user().is_some() || u.password().is_some()) {
                self.ui().notice.setStringValue(&ns("Blocked a link that hides its real site behind an @"));
                return decide.call((WKNavigationActionPolicy::Cancel,));
            }
            let clean = (main && unsafe { action.navigationType() } == WKNavigationType::LinkActivated)
                .then(|| unsafe { action.request().URL() }.and_then(|u| u.absoluteString()))
                .flatten()
                .filter(|_| settings::get().strip)
                .and_then(|u| privacy::strip_tracking(&u.to_string()))
                .and_then(|u| address(&u));
            match clean {
                Some(url) => {
                    decide.call((WKNavigationActionPolicy::Cancel,));
                    unsafe { view.loadRequest(&request(&url)) };
                }
                None => decide.call((WKNavigationActionPolicy::Allow,)),
            }
        }
        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        unsafe fn decide_response(
            &self,
            _: &WKWebView,
            response: &WKNavigationResponse,
            decide: &block2::DynBlock<dyn Fn(WKNavigationResponsePolicy)>,
        ) {
            decide.call((if unsafe { response.canShowMIMEType() } {
                WKNavigationResponsePolicy::Allow
            } else {
                WKNavigationResponsePolicy::Download
            },));
        }
        #[unsafe(method(webView:navigationResponse:didBecomeDownload:))]
        unsafe fn response_download(&self, _: &WKWebView, _: &WKNavigationResponse, download: &WKDownload) {
            unsafe { download.setDelegate(Some(ProtocolObject::from_ref(self))) };
        }
        #[unsafe(method(webView:navigationAction:didBecomeDownload:))]
        unsafe fn action_download(&self, _: &WKWebView, _: &WKNavigationAction, download: &WKDownload) {
            unsafe { download.setDelegate(Some(ProtocolObject::from_ref(self))) };
        }
    }
    unsafe impl WKUIDelegate for Controller {
        // Pages that ask for a new window get a tab in the same profile. The page is built
        // from WebKit's own configuration, which keeps window.opener working for sign-in popups.
        #[unsafe(method_id(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:))]
        unsafe fn popup(
            &self,
            view: &WKWebView,
            config: &WKWebViewConfiguration,
            action: &WKNavigationAction,
            _: &WKWindowFeatures,
        ) -> Option<Retained<WKWebView>> {
            let url = unsafe { action.request().URL() }
                .and_then(|u| u.absoluteString())
                .map(|u| u.to_string())
                .unwrap_or_default();
            self.open_popup(view, config, &url)
        }
        #[unsafe(method(webViewDidClose:))]
        unsafe fn page_closed(&self, view: &WKWebView) {
            if let Some(id) = self.id_of(view) {
                self.close(id);
            }
        }
        #[unsafe(method(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:))]
        unsafe fn alert(&self, _: &WKWebView, message: &NSString, frame: &WKFrameInfo, done: &block2::DynBlock<dyn Fn()>) {
            self.ask(frame, &message.to_string(), false);
            done.call(());
        }
        #[unsafe(method(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:))]
        unsafe fn confirm(&self, _: &WKWebView, message: &NSString, frame: &WKFrameInfo, done: &block2::DynBlock<dyn Fn(objc2::runtime::Bool)>) {
            done.call((self.ask(frame, &message.to_string(), true).into(),));
        }
        #[unsafe(method(webView:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:))]
        unsafe fn prompt(&self, _: &WKWebView, prompt: &NSString, initial: Option<&NSString>, frame: &WKFrameInfo, done: &block2::DynBlock<dyn Fn(*mut NSString)>) {
            let host = unsafe { frame.securityOrigin().host() }.to_string();
            let answer = self.ask_text(&format!("{host} asks"), &prompt.to_string(), &initial.map(|i| i.to_string()).unwrap_or_default());
            done.call((answer.as_ref().map_or(std::ptr::null_mut(), |a| Retained::as_ptr(a) as *mut NSString),));
        }
        // Camera and microphone are asked for per request and never remembered.
        #[unsafe(method(webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:))]
        unsafe fn capture(&self, _: &WKWebView, origin: &WKSecurityOrigin, _: &WKFrameInfo, kind: WKMediaCaptureType, decide: &block2::DynBlock<dyn Fn(WKPermissionDecision)>) {
            let what = if kind == WKMediaCaptureType::Camera {
                "camera"
            } else if kind == WKMediaCaptureType::Microphone {
                "microphone"
            } else {
                "camera and microphone"
            };
            let host = unsafe { origin.host() }.to_string();
            let allowed = self.permit(&security_origin(origin), what, &format!("Allow {host} to use your {what}?"), "The site can use it until you close or reload the tab.");
            decide.call((if allowed { WKPermissionDecision::Grant } else { WKPermissionDecision::Deny },));
        }
        // Motion sensors are a fingerprinting surface, so they are asked for like the camera.
        #[unsafe(method(webView:requestDeviceOrientationAndMotionPermissionForOrigin:initiatedByFrame:decisionHandler:))]
        unsafe fn motion(&self, _: &WKWebView, origin: &WKSecurityOrigin, _: &WKFrameInfo, decide: &block2::DynBlock<dyn Fn(WKPermissionDecision)>) {
            let host = unsafe { origin.host() }.to_string();
            let allowed = self.permit(&security_origin(origin), "motion", &format!("Allow {host} to read motion sensors?"), "Sites can use sensor readings to recognise a device.");
            decide.call((if allowed { WKPermissionDecision::Grant } else { WKPermissionDecision::Deny },));
        }
        // File inputs open the system picker. The sandbox grants only the chosen files.
        #[unsafe(method(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:))]
        unsafe fn choose_files(&self, _: &WKWebView, wanted: &WKOpenPanelParameters, _: &WKFrameInfo, done: &block2::DynBlock<dyn Fn(*mut NSArray<NSURL>)>) {
            let panel = NSOpenPanel::openPanel(self.mtm());
            unsafe {
                panel.setAllowsMultipleSelection(wanted.allowsMultipleSelection());
                panel.setCanChooseDirectories(wanted.allowsDirectories());
            }
            if panel.runModal() == NSModalResponseOK {
                let urls = panel.URLs();
                done.call((Retained::as_ptr(&urls) as *mut NSArray<NSURL>,));
            } else {
                done.call((std::ptr::null_mut(),));
            }
        }
    }
    impl Controller {
        #[unsafe(method(addExtension:))]
        fn add_extension(&self, _: &AnyObject) {
            let panel = NSOpenPanel::openPanel(self.mtm());
            panel.setCanChooseDirectories(true);
            panel.setCanChooseFiles(true);
            panel.setAllowsMultipleSelection(false);
            panel.setMessage(Some(&ns("Choose an unpacked extension folder (the one holding manifest.json) or its zip archive.")));
            panel.setPrompt(Some(&ns("Add")));
            if panel.runModal() == NSModalResponseOK
                && let Some(path) = panel.URL().and_then(|u| u.path())
            {
                self.install_extension(std::path::Path::new(&path.to_string()));
            }
        }
        #[unsafe(method(removeExtension:))]
        fn remove_extension_item(&self, sender: &AnyObject) { self.remove_extension(tag_of(sender) as usize); }
        #[unsafe(method(extensionClicked:))]
        fn extension_clicked(&self, sender: &AnyObject) {
            self.ui().addons.setHidden(true);
            self.run_extension(tag_of(sender) as usize);
        }
        #[unsafe(method(extensionOptions:))]
        fn extension_options_item(&self, sender: &AnyObject) { self.addon_settings(tag_of(sender) as usize); }
        #[unsafe(method(toggleAddons:))]
        fn toggle_addons_item(&self, _: &AnyObject) {
            self.ui().privacy.setHidden(true);
            self.ui().downloads_panel.setHidden(true);
            self.toggle_addons();
        }
        #[unsafe(method(togglePrivacy:))]
        fn toggle_privacy_item(&self, _: &AnyObject) { self.toggle_privacy(); }
        #[unsafe(method(privacyMode:))]
        fn privacy_mode(&self, sender: &AnyObject) { self.set_mode(tag_of(sender).max(0) as usize); }
        #[unsafe(method(toggleDownloads:))]
        fn toggle_downloads_item(&self, _: &AnyObject) { self.toggle_downloads(); }
        #[unsafe(method(downloadReveal:))]
        fn download_reveal(&self, sender: &AnyObject) { self.reveal_download(tag_of(sender).max(0) as usize); }
        #[unsafe(method(downloadsClear:))]
        fn downloads_clear(&self, _: &AnyObject) { self.clear_downloads(); }
        #[unsafe(method(moveTabUp:))]
        fn move_tab_up(&self, _: &AnyObject) { self.move_tab(true); }
        #[unsafe(method(moveTabDown:))]
        fn move_tab_down(&self, _: &AnyObject) { self.move_tab(false); }
        #[unsafe(method(duplicateTab:))]
        fn duplicate_tab_item(&self, _: &AnyObject) { self.duplicate_tab(); }
        #[unsafe(method(permissionsReset:))]
        fn permissions_reset(&self, _: &AnyObject) { self.forget_permissions(); }
        #[unsafe(method(siteToggle:))]
        fn site_toggle(&self, _: &AnyObject) { self.toggle_site(); }
        #[unsafe(method(listToggle:))]
        fn list_toggle(&self, sender: &AnyObject) { self.toggle_list(tag_of(sender).max(0) as usize); }
        #[unsafe(method(listAdd:))]
        fn list_add(&self, _: &AnyObject) { self.add_list(); }
        #[unsafe(method(listRemove:))]
        fn list_remove(&self, _: &AnyObject) { self.remove_list(); }
        #[unsafe(method(listsOpen:))]
        fn lists_open(&self, _: &AnyObject) {
            let open = &self.ui().lists_open;
            open.set(!open.get());
            self.fill_privacy();
        }
        #[unsafe(method(listsUpdate:))]
        fn lists_update(&self, _: &AnyObject) { lists::refresh_all(); }
        #[unsafe(method(noop:))]
        fn noop(&self, _: &AnyObject) {}
        #[unsafe(method(autofillUnlock:))]
        fn autofill_unlock(&self, _: &AnyObject) {
            self.ui().autofill_open.set(true);
            self.fill_addons();
        }
        #[unsafe(method(autofillFill:))]
        fn autofill_fill_item(&self, sender: &AnyObject) { self.autofill_fill(tag_of(sender) as usize); }
        #[unsafe(method(autofillRemove:))]
        fn autofill_remove_item(&self, sender: &AnyObject) { self.autofill_remove(tag_of(sender) as usize); }
        #[unsafe(method(autofillAddCard:))]
        fn autofill_add_card_item(&self, _: &AnyObject) { self.autofill_add_card(); }
        #[unsafe(method(autofillAddContact:))]
        fn autofill_add_contact_item(&self, _: &AnyObject) { self.autofill_add_contact(); }
        #[unsafe(method(newWindow:))]
        fn new_window_item(&self, _: &AnyObject) { self.new_window(); }
        #[unsafe(method(moveTabToWindow:))]
        fn move_tab_to_window_item(&self, _: &AnyObject) { self.move_to_other_window(self.ui().active.get()); }
        #[unsafe(method(newPrivateTab:))]
        fn new_private_tab(&self, _: &AnyObject) { self.create(store::PRIVATE); }
        #[unsafe(method(findOpen:))]
        fn find_open(&self, _: &AnyObject) {
            let ui = self.ui();
            if self.active_view().is_some() {
                ui.find.setHidden(false);
                ui.window.makeFirstResponder(Some(&ui.find_input));
            }
        }
        #[unsafe(method(findEnter:))]
        fn find_enter(&self, _: &AnyObject) { self.find_next(); }
        #[unsafe(method(openPalette:))]
        fn open_palette(&self, _: &AnyObject) {
            let ui = self.ui();
            ui.palette_typed.set(false);
            ui.palette_input.setStringValue(&ns(""));
            ui.palette.setHidden(false);
            self.fill_palette();
            ui.window.makeFirstResponder(Some(&ui.palette_input));
        }
        #[unsafe(method(paletteEnter:))]
        fn palette_enter(&self, _: &AnyObject) { self.take_hit(self.ui().pick.get()); }
        #[unsafe(method(paletteClicked:))]
        fn palette_clicked(&self, sender: &AnyObject) { self.take_hit(tag_of(sender) as usize); }
        #[unsafe(method(reopenTab:))]
        fn reopen_tab(&self, _: &AnyObject) {
            let ui = self.ui();
            let last = ui.closed.borrow_mut().pop();
            if let Some((profile, url)) = last
                && let Ok(id) = store::add_in(&ui.db, ui.number, &profile, &url)
            {
                self.refresh();
                self.extension_opened(id);
                self.show(id);
            }
        }
        #[unsafe(method(zoomIn:))]
        fn zoom_in(&self, _: &AnyObject) { self.zoom(1.1); }
        #[unsafe(method(zoomOut:))]
        fn zoom_out(&self, _: &AnyObject) { self.zoom(1. / 1.1); }
        #[unsafe(method(zoomReset:))]
        fn zoom_reset(&self, _: &AnyObject) { self.zoom(0.); }
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observed(
            &self,
            path: Option<&NSString>,
            object: Option<&AnyObject>,
            _: Option<&NSDictionary<NSKeyValueChangeKey, AnyObject>>,
            _: *mut std::ffi::c_void,
        ) {
            let view = object.and_then(|o| {
                self.ui()
                    .views
                    .borrow()
                    .values()
                    .find(|v| std::ptr::eq(&***v as *const WKWebView as *const AnyObject, o))
                    .cloned()
            });
            if path.is_some_and(|p| p.to_string() == "estimatedProgress") {
                return self.sync_progress();
            }
            if let Some(view) = view {
                self.record_title(&view);
            }
        }
        #[unsafe(method(go:))]
        fn go(&self, _: &AnyObject) {
            // Handing focus to the suggestions must not count as pressing Return.
            if self.ui().suggesting.get() {
                return;
            }
            self.navigate(&self.ui().entry.stringValue().to_string());
        }
        #[unsafe(method(homeGo:))]
        fn home_go(&self, _: &AnyObject) {
            let field = &self.ui().home_entry;
            let text = field.stringValue().to_string();
            if !text.trim().is_empty() {
                field.setStringValue(&ns(""));
                self.navigate(&text);
            }
        }
        #[unsafe(method(tabClicked:))]
        fn tab_clicked(&self, sender: &AnyObject) {
            // Pressing a row shows its tab at once. If the press turns into a drag onto the
            // page, the tab that was in front before is the one it splits with.
            self.ui().split.before.set(self.ui().active.get());
            self.ui().split.consumed.set(false);
            self.show(tag_of(sender) as i64);
        }
        #[unsafe(method(closeClicked:))]
        fn close_clicked(&self, sender: &AnyObject) { self.close(tag_of(sender) as i64); }
        #[unsafe(method(pinClicked:))]
        fn pin_clicked(&self, sender: &AnyObject) {
            let url = self.ui().pins.borrow().get(tag_of(sender) as usize).map(|p| p.2.clone());
            if let Some(url) = url { self.navigate(&url); }
        }
        #[unsafe(method(addFavourite:))]
        fn add_favourite_item(&self, _: &AnyObject) { self.toggle_favourite(); }
        #[unsafe(method(toggleFavourite:))]
        fn toggle_favourite_item(&self, _: &AnyObject) { self.toggle_favourite(); }
        #[unsafe(method(removeFavourite:))]
        fn remove_favourite_item(&self, sender: &AnyObject) { self.remove_favourite(tag_of(sender) as usize); }
        #[unsafe(method(quitApp:))]
        fn quit_app(&self, _: &AnyObject) {
            self.before_quit();
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }
        #[unsafe(method(openSettings:))]
        fn open_settings_item(&self, _: &AnyObject) { self.open_settings(); }
        #[unsafe(method(settingChanged:))]
        fn setting_changed_item(&self, sender: &AnyObject) { self.setting_changed(sender); }
        #[unsafe(method(bookmarkPage:))]
        fn bookmark_page_item(&self, _: &AnyObject) { self.bookmark_page(); }
        #[unsafe(method(importBookmarks:))]
        fn import_bookmarks_item(&self, _: &AnyObject) { self.import_bookmarks(); }
        #[unsafe(method(showHistory:))]
        fn show_history_item(&self, _: &AnyObject) { self.open_library(0); }
        #[unsafe(method(showBookmarks:))]
        fn show_bookmarks_item(&self, _: &AnyObject) { self.open_library(1); }
        #[unsafe(method(libraryTab:))]
        fn library_tab_item(&self, _: &AnyObject) { self.fill_library(); }
        #[unsafe(method(libraryOpen:))]
        fn library_open_item(&self, sender: &AnyObject) { self.library_open(tag_of(sender)); }
        #[unsafe(method(libraryDelete:))]
        fn library_delete_item(&self, sender: &AnyObject) { self.library_delete(tag_of(sender)); }
        #[unsafe(method(libraryDeleteDay:))]
        fn library_delete_day_item(&self, sender: &AnyObject) { self.library_delete_day(tag_of(sender)); }
        #[unsafe(method(clearHistory:))]
        fn clear_history_item(&self, _: &AnyObject) { self.clear_history(); }
        #[unsafe(method(clearData:))]
        fn clear_data_item(&self, _: &AnyObject) { self.clear_data(); }
        #[unsafe(method(viewSource:))]
        fn view_source_item(&self, _: &AnyObject) { self.view_source(); }
        #[unsafe(method(printPage:))]
        fn print_page_item(&self, _: &AnyObject) { self.print_page(); }
        #[unsafe(method(copyAddress:))]
        fn copy_address_item(&self, _: &AnyObject) { self.copy_address(); }
        #[unsafe(method(reloadHard:))]
        fn reload_hard(&self, _: &AnyObject) {
            if let Some(v) = self.active_view() { unsafe { v.reloadFromOrigin(); } }
        }
        #[unsafe(method(folderClicked:))]
        fn folder_clicked(&self, sender: &AnyObject) {
            let ui = self.ui();
            let Some(profile) = ui.groups.borrow().get(tag_of(sender) as usize).cloned() else { return };
            if !ui.collapsed.borrow_mut().remove(&profile) {
                ui.collapsed.borrow_mut().insert(profile);
            }
            self.refresh();
        }
        #[unsafe(method_id(menuForGroup:))]
        fn menu_for_group(&self, index: isize) -> Option<Retained<NSMenu>> { Some(self.group_menu(index)) }
        #[unsafe(method(profileRename:))]
        fn profile_rename(&self, sender: &AnyObject) {
            let id = store::profile_ids(&self.ui().db).get(tag_of(sender).max(0) as usize).cloned();
            if let Some(id) = id { self.rename_profile(&id); }
        }
        #[unsafe(method(profileDelete:))]
        fn profile_delete(&self, sender: &AnyObject) {
            let id = store::profile_ids(&self.ui().db).get(tag_of(sender).max(0) as usize).cloned();
            if let Some(id) = id { self.delete_profile(&id); }
        }
        #[unsafe(method(obsidianChoose:))]
        fn obsidian_choose(&self, _: &AnyObject) { self.choose_vault(); }
        #[unsafe(method(obsidianForget:))]
        fn obsidian_forget(&self, _: &AnyObject) { self.forget_vault(); }
        #[unsafe(method(openFile:))]
        fn open_file_item(&self, _: &AnyObject) { self.open_file(); }
        #[unsafe(method(agentCopyClaude:))]
        fn agent_copy_claude(&self, _: &AnyObject) { self.agent_copy(0); }
        #[unsafe(method(agentCopyCodex:))]
        fn agent_copy_codex(&self, _: &AnyObject) { self.agent_copy(1); }
        #[unsafe(method(agentCopyJson:))]
        fn agent_copy_json(&self, _: &AnyObject) { self.agent_copy(2); }
        #[unsafe(method(agentNewToken:))]
        fn agent_new_token(&self, _: &AnyObject) { agent::new_token(&self.ui().db); self.agent_copy(0); with_app(|w| w.settings_refresh()); }
        #[unsafe(method(askAgent:))]
        fn ask_agent_item(&self, _: &AnyObject) { self.ask_agent(); }
        #[unsafe(method(agentRunClaude:))]
        fn agent_run_claude(&self, _: &AnyObject) { self.agent_copy(3); }
        #[unsafe(method(agentRunCodex:))]
        fn agent_run_codex(&self, _: &AnyObject) { self.agent_copy(4); }
        #[unsafe(method(agentRunOther:))]
        fn agent_run_other(&self, _: &AnyObject) { self.agent_copy(5); }
        #[unsafe(method(saveBook:))]
        fn save_book_item(&self, _: &AnyObject) { self.save_book(); }
        #[unsafe(method(markupPdf:))]
        fn markup_item(&self, _: &AnyObject) { self.toggle_markup(); }
        #[unsafe(method(markupHighlight:))]
        fn markup_highlight(&self, _: &AnyObject) { self.markup_mark(false); }
        #[unsafe(method(markupUnderline:))]
        fn markup_underline(&self, _: &AnyObject) { self.markup_mark(true); }
        #[unsafe(method(markupNote:))]
        fn markup_note_item(&self, _: &AnyObject) { self.markup_note(); }
        #[unsafe(method(markupSave:))]
        fn markup_save_item(&self, _: &AnyObject) { self.markup_save(); }
        #[unsafe(method(markupDone:))]
        fn markup_done(&self, _: &AnyObject) { self.toggle_markup(); }
        #[unsafe(method(newProfile:))]
        fn new_profile_item(&self, _: &AnyObject) { self.new_profile(); }
        #[unsafe(method(renameProfile:))]
        fn rename_profile_item(&self, sender: &AnyObject) {
            let profile = self.ui().groups.borrow().get(tag_of(sender) as usize).cloned();
            if let Some(p) = profile { self.rename_profile(&p); }
        }
        #[unsafe(method(deleteProfile:))]
        fn delete_profile_item(&self, sender: &AnyObject) {
            let profile = self.ui().groups.borrow().get(tag_of(sender) as usize).cloned();
            if let Some(p) = profile { self.delete_profile(&p); }
        }
        #[unsafe(method(groupAdd:))]
        fn group_add(&self, sender: &AnyObject) {
            let profile = self.ui().groups.borrow().get(tag_of(sender) as usize).cloned();
            if let Some(profile) = profile {
                self.ui().collapsed.borrow_mut().remove(&profile);
                self.create(&profile);
            }
        }
        #[unsafe(method(newTab:))]
        fn new_tab(&self, _: &AnyObject) {
            let profile = self.active_profile().unwrap_or_else(|| store::PERSONAL.into());
            self.create(&profile);
        }
        #[unsafe(method(settingsSection:))]
        fn settings_section_item(&self, sender: &AnyObject) { self.settings_section(sender); }
        #[unsafe(method(siteForget:))]
        fn site_forget_item(&self, sender: &AnyObject) { self.site_forget(sender); }
        #[unsafe(method(makeDefault:))]
        fn make_default_item(&self, _: &AnyObject) { self.make_default(); }
        #[unsafe(method(openDownloadsFolder:))]
        fn open_downloads_item(&self, _: &AnyObject) { self.open_downloads_folder(); }
        #[unsafe(method(openPasswords:))]
        fn open_passwords_item(&self, _: &AnyObject) { self.open_passwords(); }
        #[unsafe(method(settingsAddons:))]
        fn settings_addons(&self, _: &AnyObject) {
            self.close_settings();
            self.toggle_addons();
        }
        #[unsafe(method(settingsPrivacy:))]
        fn settings_privacy(&self, _: &AnyObject) {
            self.close_settings();
            self.toggle_privacy();
        }
        #[unsafe(method(pinTab:))]
        fn pin_tab(&self, _: &AnyObject) { self.toggle_pin(self.ui().active.get()); }
        #[unsafe(method(unpinClicked:))]
        fn unpin_clicked(&self, sender: &AnyObject) { self.toggle_pin(tag_of(sender) as i64); }
        #[unsafe(method_id(menuForTab:))]
        fn menu_for_tab(&self, id: isize) -> Option<Retained<NSMenu>> { Some(self.tab_menu(id as i64)) }
        #[unsafe(method(splitWithTab:))]
        fn split_with_tab(&self, sender: &AnyObject) { self.split_with(tag_of(sender) as i64, true); }
        #[unsafe(method(splitEnd:))]
        fn split_end(&self, _: &AnyObject) { self.split_leave(); }
        #[unsafe(method(moveTabTagged:))]
        fn move_tab_tagged(&self, sender: &AnyObject) { self.move_to_other_window(tag_of(sender) as i64); }
        #[unsafe(method(tabDragging:))]
        fn tab_dragging_item(&self, sender: &ui::Row) { self.tab_dragging(sender); }
        #[unsafe(method(splitNext:))]
        fn split_next_item(&self, _: &AnyObject) { self.split_next(); }
        #[unsafe(method(splitClose:))]
        fn split_close_item(&self, sender: &AnyObject) { self.split_close(tag_of(sender)); }
        #[unsafe(method(tabDropped:))]
        fn tab_dropped(&self, sender: &ui::Row) {
            if self.tab_dropped_on_page(sender) {
                return self.refresh();
            }
            // Rows are 32 points apart below a 34-point group heading.
            let index = ((sender.frame().origin.y - 34.) / 32.).round().max(0.) as usize;
            if let Err(e) = store::place(&self.ui().db, tag_of(sender) as i64, index) {
                eprintln!("Tab move: {e}");
            }
            self.refresh();
        }
        #[unsafe(method(closeTab:))]
        fn close_tab(&self, _: &AnyObject) { self.close(self.ui().active.get()); }
        #[unsafe(method(back:))]
        fn back(&self, _: &AnyObject) {
            if let Some(v) = self.active_view() { unsafe { v.goBack(); } }
        }
        #[unsafe(method(forward:))]
        fn forward(&self, _: &AnyObject) {
            if let Some(v) = self.active_view() { unsafe { v.goForward(); } }
        }
        #[unsafe(method(reload:))]
        fn reload(&self, _: &AnyObject) {
            if let Some(v) = self.active_view() { unsafe { v.reload(); } }
        }
        #[unsafe(method(nextTab:))]
        fn next_tab(&self, _: &AnyObject) { self.step(1); }
        #[unsafe(method(previousTab:))]
        fn previous_tab(&self, _: &AnyObject) { self.step(-1); }
        #[unsafe(method(toggleSidebar:))]
        fn toggle_sidebar(&self, _: &AnyObject) {
            let hidden = &self.ui().sidebar_hidden;
            hidden.set(!hidden.get());
            self.layout();
        }
        #[unsafe(method(toggleReader:))]
        fn toggle_reader_item(&self, _: &AnyObject) { self.reader_toggle(); }
        #[unsafe(method(showHighlights:))]
        fn show_highlights_item(&self, _: &AnyObject) { self.reader_show_all(); }
        #[unsafe(method(focusAddress:))]
        fn focus_address(&self, _: &AnyObject) { self.focus_entry(); }
        #[unsafe(method(sleepOthers:))]
        fn sleep_others(&self,_:&AnyObject){self.unload_background();}
    }
);
impl Controller {
    fn ui(&self) -> &Ui {
        self.ivars().get().unwrap()
    }
    fn zoom(&self, factor: f64) {
        if let Some(v) = self.active_view() {
            let next = if factor == 0. { 1. } else { (unsafe { v.pageZoom() } * factor).clamp(0.5, 3.) };
            unsafe { v.setPageZoom(next) };
            // Remembered for the site, like other browsers.
            let host = self.active_host();
            let private = self.active_profile().as_deref() == Some(store::PRIVATE);
            if !host.is_empty() && !private && let Err(e) = store::set_zoom(&self.ui().db, &host, next) {
                eprintln!("Zoom write: {e}");
            }
        }
    }
    fn ask(&self, frame: &WKFrameInfo, message: &str, cancellable: bool) -> bool {
        let host = unsafe { frame.securityOrigin().host() }.to_string();
        thread_local! {
            static RECENT: RefCell<Vec<Instant>> = const { RefCell::new(Vec::new()) };
        }
        let flood = RECENT.with_borrow_mut(|recent| {
            recent.retain(|at| at.elapsed() < Duration::from_secs(20));
            recent.push(Instant::now());
            recent.len() > 3
        });
        if flood {
            self.ui().notice.setStringValue(&ns(&format!("{host} keeps opening dialogs. They are being dismissed.")));
            return false;
        }
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(&ns(&format!("{host} says")));
        alert.setInformativeText(&ns(&message.chars().take(600).collect::<String>()));
        alert.addButtonWithTitle(&ns("OK"));
        if cancellable {
            alert.addButtonWithTitle(&ns("Cancel"));
        }
        alert.runModal() == NSAlertFirstButtonReturn
    }
    fn is_palette(&self, note: &NSNotification) -> bool {
        self.is_field(note, &self.ui().palette_input)
    }
    fn find_next(&self) {
        let ui = self.ui();
        let text = ui.find_input.stringValue();
        let Some(v) = self.active_view() else { return };
        if text.is_empty() {
            return;
        }
        let this = self.retain();
        let wanted = text.to_string();
        let found = RcBlock::new(move |result: std::ptr::NonNull<WKFindResult>| {
            let hit = unsafe { result.as_ref().matchFound() };
            this.ui().notice.setStringValue(&ns(&if hit { String::new() } else { format!("No matches for {wanted}") }));
        });
        unsafe {
            let options = WKFindConfiguration::new(self.mtm());
            options.setWraps(true);
            v.findString_withConfiguration_completionHandler(&text, Some(&options), &found);
        }
    }
    fn is_field(&self, note: &NSNotification, field: &NSTextField) -> bool {
        unsafe { note.object() }.is_some_and(|o| std::ptr::eq(&*o, field as *const NSTextField as *const AnyObject))
    }
    fn close_palette(&self) {
        let ui = self.ui();
        ui.palette.setHidden(true);
        if let Some(v) = self.active_view() {
            ui.window.makeFirstResponder(Some(&v));
        } else {
            ui.window.makeFirstResponder(Some(&ui.home_entry));
        }
    }
    fn take_hit(&self, index: usize) {
        let ui = self.ui();
        let typed = ui.palette_input.stringValue().to_string();
        let choice = match ui.hits.borrow().get(index) {
            Some(Hit { pick: Pick::Tab(id), .. }) => Pick::Tab(*id),
            Some(Hit { pick: Pick::Go(to), .. }) => Pick::Go(to.clone()),
            None => Pick::Go(typed),
        };
        ui.palette.setHidden(true);
        match choice {
            Pick::Tab(id) => {
                self.show(id);
                self.close_palette();
            }
            Pick::Go(to) => self.navigate(&to),
        }
    }
    /// Search open tabs, favourites and local history. Nothing leaves the machine.
    fn fill_palette(&self) {
        let ui = self.ui();
        let m = self.mtm();
        let typed = ui.palette_input.stringValue().to_string();
        let query = typed.trim().to_lowercase();
        let mut hits: Vec<Hit> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for t in store::tabs(&ui.db).unwrap_or_default() {
            if t.url == store::BLANK {
                continue;
            }
            if query.is_empty() || t.title.to_lowercase().contains(&query) || t.url.to_lowercase().contains(&query) {
                seen.insert(t.url.clone());
                let title = if t.title.is_empty() { host_of(&t.url) } else { t.title };
                hits.push(Hit { host: host_of(&t.url), title, detail: "Open tab", pick: Pick::Tab(t.id) });
            }
        }
        if !query.is_empty() {
            for (_, name, url) in ui.pins.borrow().iter() {
                if name.to_lowercase().contains(&query) && seen.insert(url.clone()) {
                    hits.push(Hit { host: host_of(url), title: name.clone(), detail: "Favourite", pick: Pick::Go(url.clone()) });
                }
            }
            for (url, title) in store::search_bookmarks(&ui.db, &query, 5).unwrap_or_default() {
                if seen.insert(url.clone()) {
                    let title = if title.is_empty() { url.clone() } else { title };
                    hits.push(Hit { host: host_of(&url), title, detail: "Bookmark", pick: Pick::Go(url) });
                }
            }
            for (url, title) in store::recall(&ui.db, &query, 5).unwrap_or_default() {
                if seen.insert(url.clone()) {
                    let title = if title.is_empty() { url.clone() } else { title };
                    hits.push(Hit { host: host_of(&url), title, detail: "History", pick: Pick::Go(url) });
                }
            }
            hits.truncate(6);
            hits.push(Hit { host: String::new(), title: typed.trim().to_owned(), detail: "Search or open", pick: Pick::Go(typed.clone()) });
        }
        hits.truncate(7);
        // From the address field, what was typed comes first, as in any address bar.
        if ui.palette_typed.get() && !query.is_empty() && let Some(typed_row) = hits.pop() {
            hits.insert(0, typed_row);
        }
        for row in ui.hit_rows.borrow().iter() {
            row.removeFromSuperview();
        }
        let width = ui.palette.frame().size.width;
        let target: &AnyObject = self;
        let rows: Vec<Retained<ui::Row>> = hits
            .iter()
            .enumerate()
            .map(|(index, hit)| {
                let row = ui::Row::new(m, rect(8., 54. + index as f64 * 38., width - 16., 36.), index as isize, 9., 0., target, sel!(paletteClicked:));
                let mark: Retained<NSImageView> = match self.site_icon(&hit.host, 20.) {
                    Some(icon) => icon,
                    None => ui::plain_mark(m, if hit.host.is_empty() { "magnifyingglass" } else { "globe" }, 20.),
                };
                mark.setFrame(rect(10., 8., 20., 20.));
                row.addSubview(&mark);
                let title = ui::label(m, &hit.title, 13., ui::REGULAR, &ui::rgb(ui::FROST, 0.95));
                title.setFrame(rect(40., 9., width - 16. - 40. - 120., 18.));
                row.addSubview(&title);
                let detail = ui::label(m, hit.detail, 11., ui::REGULAR, &ui::rgb(ui::FROST, 0.42));
                detail.setAlignment(NSTextAlignment::Right);
                detail.setFrame(rect(width - 16. - 116., 11., 104., 14.));
                row.addSubview(&detail);
                ui.palette.addSubview(&row);
                row
            })
            .collect();
        let height = if rows.is_empty() { 50. } else { 62. + rows.len() as f64 * 38. };
        let frame = ui.palette.frame();
        ui.palette.setFrame(rect(frame.origin.x, frame.origin.y, width, height));
        *ui.hits.borrow_mut() = hits;
        *ui.hit_rows.borrow_mut() = rows;
        ui.pick.set(0);
        self.mark_pick();
    }
    fn mark_pick(&self) {
        let ui = self.ui();
        for (index, row) in ui.hit_rows.borrow().iter().enumerate() {
            row.set_selected(index == ui.pick.get());
        }
    }
    /// Keep the new-tab scene in step with what is on screen. It exists only while a new
    /// tab is visible, so it costs nothing the rest of the time.
    fn animate(&self) {
        let ui = self.ui();
        let chosen = settings::get();
        let showing = !ui.home.isHidden();
        // The plain pond: text that only moves, driven by a slow timer while it can be seen.
        let pond = showing && chosen.scene == 0;
        ui.water.setHidden(!pond);
        for fish in ui.sprites.borrow().iter() {
            fish.setHidden(!pond);
        }
        let swim = pond
            && chosen.animate
            && ui.window.occlusionState().contains(NSWindowOcclusionState::Visible)
            && !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
        if swim && ui.timer.borrow().is_none() {
            let this = self.retain();
            let tick = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| this.tick());
            let timer = unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(pond::STEP, true, &tick) };
            timer.setTolerance(0.05);
            *ui.timer.borrow_mut() = Some(timer);
        } else if !swim && let Some(timer) = ui.timer.borrow_mut().take() {
            timer.invalidate();
        }
        // The optional shark scene.
        let wanted = showing && chosen.scene == 1;
        let still = !chosen.animate;
        let stale = ui.scene.borrow().is_some() && (!wanted || ui.scene_still.get() != still);
        if stale && let Some(old) = ui.scene.borrow_mut().take() {
            old.removeFromSuperview();
        }
        if !wanted || ui.scene.borrow().is_some() {
            return;
        }
        let m = self.mtm();
        // A sealed page: no network, no storage, nothing but the bundled drawing code.
        let page = format!(
            "<!doctype html><meta charset=utf-8><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'\">\
             <style>html,body{{margin:0;height:100%;background:#000;overflow:hidden;cursor:default;-webkit-user-select:none}}\
             canvas{{display:block;width:100vw;height:100vh;font-family:ui-monospace,Menlo,monospace}}</style>\
             <canvas></canvas><script>const FIS={{still:{still}}};{}</script>",
            include_str!("newtab.js")
        );
        let view = unsafe {
            let config = WKWebViewConfiguration::new(m);
            config.setWebsiteDataStore(&WKWebsiteDataStore::nonPersistentDataStore(m));
            let view = WKWebView::initWithFrame_configuration(WKWebView::alloc(m), ui.home.bounds(), &config);
            view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
            view.setUnderPageBackgroundColor(Some(&NSColor::blackColor()));
            view.loadHTMLString_baseURL(&ns(&page), None);
            view
        };
        // Shown a moment later, once the first frame is drawn, so there is no white flash.
        view.setAlphaValue(0.);
        ui.home.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, Some(&ui.home_pill));
        let shown = view.clone();
        let reveal = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| shown.setAlphaValue(1.));
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.35, false, &reveal) };
        ui.scene_still.set(still);
        *ui.scene.borrow_mut() = Some(view);
    }
    fn tick(&self) {
        let ui = self.ui();
        let (glyph_width, line_height) = ui.glyph;
        if let Some(pond) = ui.pond.borrow_mut().as_mut() {
            pond.step();
            for (fish, label) in pond.fish.iter().zip(ui.sprites.borrow().iter()) {
                label.setFrameOrigin(NSPoint::new((fish.x * glyph_width).round(), fish.row as f64 * line_height));
            }
        }
    }
    /// Ask the page which icon it declares, then fetch and cache it.
    fn find_icon(&self, view: &WKWebView) {
        let Some(id) = self.id_of(view) else { return };
        let Some(url) = unsafe { view.URL() }.and_then(|u| u.absoluteString()).map(|s| s.to_string()) else { return };
        if !url.starts_with("https://") {
            return;
        }
        let host = host_of(&url);
        // A private tab's site is not looked up anywhere, and an address that is a bare
        // number is somebody's own machine.
        if id <= 0 || host.ends_with(|c: char| c.is_ascii_digit()) || !host.contains('.') {
            return;
        }
        let listed = RcBlock::new(move |value: *mut AnyObject, _: *mut NSError| {
            if let Some(text) = unsafe { value.as_ref() }.and_then(|v| v.downcast_ref::<NSString>()) {
                // The page names its own icons. Only ones on the page's own site are fetched,
                // and only a few, so a page cannot aim the browser at other servers.
                let site = |h: &str| h.rsplit('.').take(2).collect::<Vec<_>>().join(".");
                let own: Vec<String> = text
                    .to_string()
                    .lines()
                    .filter(|line| line.starts_with("https://") && site(&host_of(line)) == site(&host))
                    .take(4)
                    .map(str::to_owned)
                    .collect();
                icons::want(&host, own, true);
            }
        });
        unsafe { view.evaluateJavaScript_completionHandler(&ns(icons::DISCOVER), Some(&listed)) };
    }
    /// Detach a page for good.
    fn retire(&self, v: &WKWebView) {
        unsafe {
            v.removeObserver_forKeyPath(self, &ns("title"));
            v.removeObserver_forKeyPath(self, &ns("estimatedProgress"));
            v.stopLoading();
            v.removeFromSuperview();
            // Close the page now, as Safari does for a closed tab, so its web content
            // process is released even while an extension still holds the view.
            let close = sel!(_close);
            if msg_send![v, respondsToSelector: close] {
                let _: () = msg_send![v, _close];
            }
        }
    }
    fn id_of(&self, view: &WKWebView) -> Option<i64> {
        self.ui()
            .views
            .borrow()
            .iter()
            .find_map(|(id, v)| std::ptr::eq(&**v, view).then_some(*id))
    }
    fn active_view(&self) -> Option<Retained<WKWebView>> {
        let ui = self.ui();
        ui.views.borrow().get(&ui.active.get()).cloned()
    }
    /// Lab only: write the visible pages as PNGs at the screen's pixel density.
    fn debug_snapshots(&self, dir: &str) {
        let ui = self.ui();
        let mut views: Vec<(String, Retained<WKWebView>)> = Vec::new();
        if let Some(v) = self.active_view() {
            views.push(("front".into(), v));
        }
        if let Some((l, r)) = ui.split.pair.get() {
            let other = if l == ui.active.get() { r } else { l };
            if let Some(v) = ui.views.borrow().get(&other).cloned() {
                views.push(("partner".into(), v));
            }
        }
        if let Some(v) = self.front_reader() {
            views.push(("reader".into(), v));
        }
        let _ = std::fs::create_dir_all(dir);
        for (name, view) in views {
            let path = format!("{dir}/{name}.png");
            let done = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
                let Some(image) = (unsafe { image.as_ref() }) else {
                    eprintln!("snapshot {path}: {:?}", unsafe { error.as_ref() }.map(|e| e.localizedDescription()));
                    return;
                };
                let png = image
                    .TIFFRepresentation()
                    .and_then(|tiff| NSBitmapImageRep::imageRepWithData(&tiff))
                    .and_then(|rep| unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) });
                if let Some(png) = png {
                    let _ = std::fs::write(&path, png.to_vec());
                    eprintln!("snapshot {path}");
                }
            });
            // Render at twice the view's width, so the page is drawn sharp at Retina size.
            let config = unsafe { WKSnapshotConfiguration::new(self.mtm()) };
            unsafe { config.setSnapshotWidth(Some(&NSNumber::new_f64(view.bounds().size.width * 2.0))) };
            unsafe { view.takeSnapshotWithConfiguration_completionHandler(Some(&config), &done) };
        }
    }
    fn active_profile(&self) -> Option<String> {
        let ui = self.ui();
        ui.db
            .query_row("SELECT profile FROM all_tabs WHERE id=?", [ui.active.get()], |r| r.get(0))
            .ok()
    }
    fn record_commit(&self, view: &WKWebView) {
        let ui = self.ui();
        let Some(id) = self.id_of(view) else { return };
        let Some(url) = unsafe { view.URL() }.and_then(|u| u.absoluteString()) else {
            return;
        };
        let value = url.to_string();
        // The inline error page commits as a blank document. Keep the failed address visible.
        if value == store::BLANK {
            return;
        }
        // A new page ends reading mode for this tab.
        self.reader_off(id);
        if id == ui.active.get() {
            self.show_address(&value);
            self.sync_navigation();
        }
        let host = host_of(&value);
        unsafe { view.setPageZoom(store::zoom_for(&ui.db, &host).unwrap_or(settings::ZOOMS[settings::get().zoom].1)) };
        // A page that moved to a site with a different blocking choice is loaded again
        // under the right rules.
        let wanted = settings::get().block && !ui.exempt.borrow().contains(&host);
        if ui.armed.borrow().get(&id).is_some_and(|armed| *armed != wanted) {
            self.arm(id, view, &host);
            unsafe { view.reload() };
        }
        if address(&value).is_some() || value.starts_with("webkit-extension://") {
            // Keep the query so searches and video pages survive sleep, minus one-time codes
            // and tokens. Fragments can carry tokens too, so they are dropped. An extension's
            // own pages route by fragment and hold no site tokens.
            let cleaned = store::without_secrets(&value);
            let resume = if value.starts_with("webkit-extension://") {
                value.as_str()
            } else {
                cleaned.split('#').next().unwrap_or(store::BLANK)
            };
            if let Err(e) = ui.db.execute(
                &format!("UPDATE {} SET url=?,title='' WHERE id=? AND url<>?", store::table(id)),
                params![resume, id, resume],
            ) {
                eprintln!("Session write failed: {e}");
            }
            self.refresh();
            self.extension_changed(id);
        }
    }
    fn record_title(&self, view: &WKWebView) {
        let ui = self.ui();
        let Some(id) = self.id_of(view) else { return };
        let title = unsafe { view.title() }.map(|t| t.to_string()).unwrap_or_default();
        if unsafe { view.URL() }.and_then(|u| u.absoluteString()).is_some_and(|u| u.to_string() == store::BLANK) {
            return;
        }
        match ui.db.execute(
            &format!("UPDATE {} SET title=? WHERE id=? AND title<>?", store::table(id)),
            params![title, id, title],
        ) {
            Ok(0) => {}
            Ok(_) => self.refresh(),
            Err(e) => eprintln!("Title write failed: {e}"),
        }
        if let Some(url) = unsafe { view.URL() }.and_then(|u| u.absoluteString()) {
            let url = url.to_string();
            let page = url.split('#').next().unwrap_or(&url);
            // Private tabs leave no history.
            if id > 0
                && address(page).is_some()
                && let Err(e) = store::visit(&ui.db, page, &title)
            {
                eprintln!("History write failed: {e}");
            }
        }
        self.extension_changed(id);
        if id == ui.active.get() {
            if !title.is_empty() {
                ui.window.setTitle(&ns(&title));
            }
            self.sync_navigation();
        }
    }
    fn explain_failure(&self, view: &WKWebView, error: &NSError) {
        // -999 is a navigation replaced by a newer one.
        if error.code() == -999 {
            return;
        }
        let page = format!(
            "<meta name=viewport content='width=device-width'><title>Page unavailable</title>\
             <body style=\"margin:0;height:100vh;display:grid;place-items:center;background:#101820;\
             color:#dce7e8;font:15px -apple-system\"><div style='max-width:420px;text-align:center'>\
             <h1 style='font-size:19px;font-weight:600'>This page did not load</h1>\
             <p style='color:#6aa3ae;line-height:1.5'>{}</p></div>",
            escape(&error.localizedDescription().to_string())
        );
        unsafe {
            view.loadHTMLString_baseURL(&ns(&page), None);
        }
    }
    fn navigate(&self, input: &str) {
        let ui = self.ui();
        let Some(url) = resolve(input) else { return };
        let Some(profile) = self.active_profile() else { return };
        let v = self.ensure(ui.active.get(), &profile, None);
        ui.home.setHidden(true);
        ui.palette.setHidden(true);
        self.animate();
        v.setHidden(false);
        unsafe {
            v.loadRequest(&request(&url));
        }
        // The field keeps showing the current page until the new one commits, so a slow
        // load never shows one site's address over another site's page.
        ui.window.makeFirstResponder(Some(&v));
        self.restyle();
    }
    fn open_popup(&self, source: &WKWebView, config: &WKWebViewConfiguration, url: &str) -> Option<Retained<WKWebView>> {
        let ui = self.ui();
        let profile = self.id_of(source).and_then(|id| {
            ui.db
                .query_row("SELECT profile FROM all_tabs WHERE id=?", [id], |r| r.get::<_, String>(0))
                .ok()
        })?;
        let start = if address(url).is_some() { url } else { store::BLANK };
        let id = store::add_in(&ui.db, ui.number, &profile, start).ok()?;
        let v = unsafe { WKWebView::initWithFrame_configuration(WKWebView::alloc(self.mtm()), ui.card.bounds(), config) };
        self.adopt(id, &v);
        self.arm(id, &v, &host_of(start));
        self.refresh();
        self.extension_opened(id);
        self.show(id);
        Some(v)
    }
    fn open_beside(&self, source: &WKWebView, url: &str, front: bool) {
        let ui = self.ui();
        if address(url).is_none() || url == store::BLANK {
            return;
        }
        let Some(profile) = self.id_of(source).and_then(|id| {
            ui.db
                .query_row("SELECT profile FROM all_tabs WHERE id=?", [id], |r| r.get::<_, String>(0))
                .ok()
        }) else {
            return;
        };
        match store::add_in(&ui.db, ui.number, &profile, url) {
            Ok(id) => {
                self.refresh();
                self.extension_opened(id);
                if front {
                    self.show(id);
                }
            }
            Err(e) => eprintln!("Create tab: {e}"),
        }
    }
    fn unload_background(&self) {
        let ui = self.ui();
        let active = ui.active.get();
        let others: Vec<i64> = ui.views.borrow().keys().copied().filter(|id| *id != active && !self.in_split(*id)).collect();
        for id in others {
            self.put_to_sleep(id);
        }
        self.restyle();
    }
    fn step(&self, by: isize) {
        let ui = self.ui();
        let ids = ui.ids.borrow().clone();
        let Some(at) = ids.iter().position(|id| *id == ui.active.get()) else { return };
        let next = (at as isize + by).rem_euclid(ids.len() as isize) as usize;
        self.show(ids[next]);
    }
    fn focus_entry(&self) {
        let ui = self.ui();
        if ui.home.isHidden() {
            if ui.sidebar_hidden.replace(false) {
                self.layout();
            }
            ui.window.makeFirstResponder(Some(&ui.entry));
        } else {
            ui.window.makeFirstResponder(Some(&ui.home_entry));
        }
    }
    fn sync_navigation(&self) {
        let ui = self.ui();
        let view = self.active_view();
        ui.back.setEnabled(view.as_ref().is_some_and(|v| unsafe { v.canGoBack() }));
        ui.forward.setEnabled(view.as_ref().is_some_and(|v| unsafe { v.canGoForward() }));
        self.sync_star();
        self.sync_reader_button();
    }
    fn create(&self, profile: &str) {
        match store::add_in(&self.ui().db, self.ui().number, profile, store::BLANK) {
            Ok(id) => {
                self.refresh();
                self.extension_opened(id);
                self.show(id);
                self.focus_entry();
            }
            Err(e) => eprintln!("Create tab: {e}"),
        }
    }
    fn close(&self, id: i64) {
        let ui = self.ui();
        if let Some(owner) = owner_of(id).filter(|o| o.ui().number != ui.number) {
            return owner.close(id);
        }
        self.split_release(id);
        let removed = ui.views.borrow_mut().remove(&id);
        if let Some(v) = removed {
            self.retire(&v);
        }
        let ids = ui.ids.borrow().clone();
        let at = ids.iter().position(|other| *other == id);
        self.extension_closed(id);
        ui.armed.borrow_mut().remove(&id);
        ui.states.borrow_mut().remove(&id);
        // Closed private tabs cannot be reopened.
        if id > 0
            && let Ok(tab) = ui.db.query_row("SELECT profile,url FROM all_tabs WHERE id=? AND url<>'about:blank'", [id], |r| Ok((r.get(0)?, r.get(1)?)))
        {
            ui.closed.borrow_mut().push(tab);
        }
        if let Err(e) = store::remove(&ui.db, id) {
            eprintln!("Close tab: {e}");
            return;
        }
        self.reader_drop(id);
        // The last private tab takes the private website data with it.
        if id < 0 && !store::tabs(&ui.db).unwrap_or_default().iter().any(|t| t.id < 0) {
            PROFILES.with_borrow_mut(|stores| stores.remove(store::PRIVATE));
        }
        self.refresh();
        self.after_leaving(id, &ids, at);
    }
    /// A tab has left this window. If it was in front, show its neighbour, or a new tab
    /// when it was the last one.
    fn after_leaving(&self, id: i64, ids: &[i64], at: Option<usize>) {
        let ui = self.ui();
        if id != ui.active.get() {
            return;
        }
        let neighbour = at.and_then(|at| ids.get(at + 1).or_else(|| at.checked_sub(1).and_then(|p| ids.get(p))).copied());
        ui.active.set(0);
        match neighbour {
            Some(next) => self.show(next),
            None => self.create(store::PERSONAL),
        }
    }
    /// The live page for a tab, created on first use inside the content card.
    fn ensure(&self, id: i64, profile: &str, load: Option<&str>) -> Retained<WKWebView> {
        let ui = self.ui();
        if let Some(v) = ui.views.borrow().get(&id).cloned() {
            return v;
        }
        let own_page = load.and_then(|url| self.extension_page(profile, url));
        let v = match &own_page {
            Some(config) => unsafe {
                WKWebView::initWithFrame_configuration(WKWebView::alloc(self.mtm()), ui.card.bounds(), config)
            },
            None => webview(self.mtm(), profile, &ui.rule, ui.card.bounds()),
        };
        self.adopt(id, &v);
        self.arm(id, &v, &load.map(host_of).unwrap_or_default());
        unsafe {
            let target = match (&own_page, load) {
                (Some(_), Some(url)) => NSURL::URLWithString(&ns(url)),
                _ => load.and_then(address),
            };
            // A tab that was slept in this session wakes where it left off.
            let kept = ui.states.borrow_mut().remove(&id).filter(|_| load.is_some());
            if let Some(state) = kept {
                v.setInteractionState(Some(&state));
            } else if let Some(url) = load.filter(|u| files::is_file(u)) {
                self.load_file(&v, url);
            } else if let Some(u) = target {
                v.loadRequest(&request(&u));
            }
        }
        v
    }
    /// Take ownership of a page: delegates, observers, gestures, and a place in the card.
    fn adopt(&self, id: i64, v: &WKWebView) {
        let ui = self.ui();
        unsafe {
            v.setAutoresizingMask(
                NSAutoresizingMaskOptions::ViewWidthSizable
                    | NSAutoresizingMaskOptions::ViewHeightSizable,
            );
            v.setNavigationDelegate(Some(ProtocolObject::from_ref(self)));
            v.setUIDelegate(Some(ProtocolObject::from_ref(self)));
            v.setAllowsBackForwardNavigationGestures(true);
            v.setAllowsMagnification(true);
            // Titles often arrive after the load finishes, so watch the property itself.
            v.addObserver_forKeyPath_options_context(
                self,
                &ns("title"),
                NSKeyValueObservingOptions::New,
                std::ptr::null_mut(),
            );
            v.addObserver_forKeyPath_options_context(
                self,
                &ns("estimatedProgress"),
                NSKeyValueObservingOptions::New,
                std::ptr::null_mut(),
            );
            v.setHidden(true);
            ui.card.addSubview(v);
        }
        ui.views.borrow_mut().insert(id, v.retain());
    }
    /// Put an address in the field with the site's own domain bright and the rest dim,
    /// so a long or crafted address cannot pass itself off as another site.
    fn show_address(&self, url: &str) {
        let field = &self.ui().entry;
        let host = host_of(url);
        let site = host.rsplit('.').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(".");
        let text = NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(), &ns(url));
        let whole = NSRange::new(0, url.encode_utf16().count());
        let colour = |alpha: f64| ui::rgb(ui::FROST, alpha);
        unsafe {
            text.addAttribute_value_range(NSForegroundColorAttributeName, &colour(0.5), whole);
            if !site.is_empty()
                && let Some(at) = url.find("://").map(|i| i + 3).and_then(|start| url[start..].find(&site).map(|i| start + i))
            {
                let from = url[..at].encode_utf16().count();
                text.addAttribute_value_range(NSForegroundColorAttributeName, &colour(1.0), NSRange::new(from, site.encode_utf16().count()));
            }
        }
        field.setAttributedStringValue(&text);
        field.setToolTip(Some(&ns(url)));
    }
    fn show(&self, id: i64) {
        self.close_settings();
        let ui = self.ui();
        // A tab in another window is shown there, and that window comes forward.
        if let Some(owner) = owner_of(id).filter(|o| o.ui().number != ui.number) {
            owner.show(id);
            owner.ui().window.makeKeyAndOrderFront(None);
            return;
        }
        let Ok((profile, url, title)) =
            ui.db
                .query_row("SELECT profile,url,title FROM all_tabs WHERE id=?", [id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
                })
        else {
            return;
        };
        // Moving between the two halves of a split keeps both on screen. Any other tab
        // ends the split first.
        let within = self.in_split(id) && self.in_split(ui.active.get());
        if !within {
            self.split_leave();
        }
        // The page being left is taken out of the window, not just hidden. WebKit only
        // counts a page as inactive, and throttles or suspends it, once it is detached.
        if let Some(old) = ui.views.borrow().get(&ui.active.get())
            && ui.active.get() != id
            && !within
        {
            old.setHidden(true);
            if lab("FIS_KEEP_ATTACHED").is_none() {
                old.removeFromSuperview();
            }
        }
        ui.active.set(id);
        // A new tab shows the native start surface and costs no web content process.
        let start = url == store::BLANK && !ui.views.borrow().contains_key(&id);
        ui.home.setHidden(!start);
        if start {
            ui.entry.setStringValue(&ns(""));
            ui.window.setTitle(&ns("New tab"));
            self.layout_home();
        } else {
            let v = self.ensure(id, &profile, Some(&url));
            if unsafe { v.superview() }.is_none() {
                v.setFrame(ui.card.bounds());
                ui.card.addSubview_positioned_relativeTo(&v, NSWindowOrderingMode::Below, None);
            }
            v.setHidden(false);
            let visible_url = unsafe { v.URL() }
                .and_then(|u| u.absoluteString())
                .filter(|u| u.to_string() != store::BLANK)
                .unwrap_or_else(|| ns(&url));
            self.show_address(&visible_url.to_string());
            ui.window
                .setTitle(&*if title.is_empty() { visible_url } else { ns(&title) });
        }
        if id > 0
            && let Err(e) = store::select(&ui.db, ui.number, id)
        {
            eprintln!("Selection write: {e}");
        }
        ui.find.setHidden(true);
        ui.addons.setHidden(true);
        ui.privacy.setHidden(true);
        ui.downloads_panel.setHidden(true);
        ui.last_used.borrow_mut().insert(id, Instant::now());
        self.reader_sync();
        self.layout_split();
        self.restyle();
        self.sync_navigation();
        self.sync_progress();
        self.animate();
        self.extension_activated(id);
    }
    /// Rebuild the sidebar rows from the catalog. Called when tabs or titles change.
    fn toggle_pin(&self, id: i64) {
        if id <= 0 {
            return self.ui().notice.setStringValue(&ns("Private tabs cannot be pinned"));
        }
        if let Err(e) = store::toggle_pin(&self.ui().db, id) {
            eprintln!("Pin: {e}");
        }
        self.refresh();
    }
    fn refresh(&self) {
        let ui = self.ui();
        let Ok(mut tabs) = store::tabs(&ui.db) else {
            return;
        };
        tabs.retain(|t| t.window == ui.number);
        let m = self.mtm();
        let target: &AnyObject = self;
        for v in ui.list.subviews().iter() {
            v.removeFromSuperview();
        }
        let mut rows = HashMap::new();
        let mut blank = HashSet::new();
        let mut ids = Vec::with_capacity(tabs.len());
        let mut profiles = store::profile_ids(&ui.db);
        for t in &tabs {
            if !profiles.contains(&t.profile) {
                profiles.push(t.profile.clone());
            }
        }
        let width = SIDEBAR - 16.;
        let mut y = 0.;
        for (index, profile) in profiles.iter().enumerate() {
            let mine: Vec<&store::Tab> = tabs.iter().filter(|t| &t.profile == profile).collect();
            let open = !ui.collapsed.borrow().contains(profile);
            let height = if open && !mine.is_empty() {
                38. + mine.len() as f64 * 32.
            } else {
                34.
            };
            let group = ui::flip(m, rect(0., y, width, height));
            ui::paint(&group, &ui::rgb(ui::WHITE, 0.045), 14.);
            let head = ui::Row::new(
                m,
                rect(2., 2., width - 4., 30.),
                index as isize,
                8.,
                0.,
                target,
                sel!(folderClicked:),
            );
            head.set_group_menu();
            let symbol = if profile == store::PRIVATE { "eyeglasses" } else { "folder" };
            let folder = ui::icon(m, symbol, 12., &ui::rgb(ui::MIST, 1.0));
            folder.setFrame(rect(9., 7., 18., 16.));
            head.addSubview(&folder);
            let name = ui::label(m, &profile_name(profile), 12.5, ui::MEDIUM, &ui::rgb(ui::FROST, 0.92));
            name.sizeToFit();
            let name_width = name.frame().size.width.min(120.);
            name.setFrame(rect(33., 7., name_width, 16.));
            head.addSubview(&name);
            let chevron = ui::icon(
                m,
                if open { "chevron.down" } else { "chevron.right" },
                8.,
                &ui::rgb(ui::FROST, 0.45),
            );
            chevron.setFrame(rect(36. + name_width, 9., 12., 12.));
            head.addSubview(&chevron);
            let count = ui::label(m, &mine.len().to_string(), 11., ui::REGULAR, &ui::rgb(ui::FROST, 0.4));
            count.setAlignment(NSTextAlignment::Right);
            count.setFrame(rect(width - 76., 8., 36., 14.));
            head.addSubview(&count);
            let plus = ui::icon_button(
                m,
                "plus",
                11.,
                &format!("New tab in {}", profile_name(profile)),
                target,
                sel!(groupAdd:),
            );
            plus.setTag(index as isize);
            plus.setFrame(rect(width - 34., 3., 24., 24.));
            head.addSubview(&plus);
            group.addSubview(&head);
            for (position, t) in mine.iter().enumerate() {
                ids.push(t.id);
                let fresh = t.url == store::BLANK;
                if fresh {
                    blank.insert(t.id);
                }
                if !open {
                    continue;
                }
                let host = host_of(&t.url);
                let title = match (fresh, t.title.is_empty(), host.is_empty()) {
                    (true, ..) => "New tab".to_owned(),
                    (_, false, _) => t.title.clone(),
                    (_, _, false) => host.clone(),
                    _ if files::is_file(&t.url) => files::file_name(&t.url),
                    _ => t.url.clone(),
                };
                let row_width = width - 8.;
                let row = ui::Row::new(
                    m,
                    rect(4., 34. + position as f64 * 32., row_width, 30.),
                    t.id as isize,
                    10.,
                    0.,
                    target,
                    sel!(tabClicked:),
                );
                // A site's own logo, or a plain symbol. Never letters.
                match self.site_icon(&host, 16.) {
                    Some(icon) => {
                        icon.setFrame(rect(9., 7., 16., 16.));
                        row.addSubview(&icon);
                    }
                    None => {
                        let mark = ui::plain_mark(m, if fresh { "plus.circle" } else { "globe" }, 16.);
                        mark.setFrame(rect(9., 7., 16., 16.));
                        row.addSubview(&mark);
                    }
                }
                let text = ui::label(m, &title, 12.5, ui::REGULAR, &ui::rgb(ui::FROST, 0.95));
                text.setFrame(rect(34., 7., row_width - 34. - 28., 16.));
                row.addSubview(&text);
                if t.pinned {
                    // A pinned tab shows its pin instead of a close button.
                    let pin = ui::icon_button(m, "pin.fill", 8.5, "Unpin tab", target, sel!(unpinClicked:));
                    pin.setTag(t.id as isize);
                    pin.setFrame(rect(row_width - 25., 5., 20., 20.));
                    pin.setContentTintColor(Some(&ui::rgb(ui::AMBER, 0.9)));
                    row.addSubview(&pin);
                } else {
                    let close = ui::icon_button(m, "xmark", 8.5, "Close tab", target, sel!(closeClicked:));
                    close.setTag(t.id as isize);
                    close.setFrame(rect(row_width - 25., 5., 20., 20.));
                    row.addSubview(&close);
                    row.set_accessory(&close);
                }
                if t.id > 0 {
                    row.set_drop(sel!(tabDropped:));
                    row.set_moving(sel!(tabDragging:));
                }
                row.setToolTip(Some(&ns(&t.url)));
                group.addSubview(&row);
                rows.insert(t.id, row);
            }
            ui.list.addSubview(&group);
            y += height + 8.;
        }
        ui.list.setFrame(rect(0., 0., width, y));
        *ui.rows.borrow_mut() = rows;
        *ui.blank.borrow_mut() = blank;
        *ui.groups.borrow_mut() = profiles;
        *ui.ids.borrow_mut() = ids;
        self.restyle();
    }
    /// Cheap per-selection update: highlight, sleeping state and the footer count.
    fn restyle(&self) {
        let ui = self.ui();
        let views = ui.views.borrow();
        let blank = ui.blank.borrow();
        for (id, row) in ui.rows.borrow().iter() {
            row.set_selected(self.on_screen(*id));
            row.setAlphaValue(if views.contains_key(id) || blank.contains(id) { 1.0 } else { 0.5 });
        }
        let total = ui.ids.borrow().len();
        let live = views.len();
        let fresh = blank.iter().filter(|id| !views.contains_key(id)).count();
        let asleep = total.saturating_sub(live + fresh);
        ui.status
            .setStringValue(&ns(&format!("{live} live  ·  {asleep} asleep")));
        ui.sleep.setEnabled(live > 1 || (live == 1 && !views.contains_key(&ui.active.get())));
    }
    fn layout(&self) {
        let ui = self.ui();
        let size = ui.root.bounds().size;
        let (w, h) = (size.width, size.height);
        let hidden = ui.sidebar_hidden.get();
        ui.sidebar.setHidden(hidden);
        ui.sidebar.setFrame(rect(0., 0., SIDEBAR, h));
        let lines = ui.pins.borrow().len().min(12).div_ceil(4) as f64;
        ui.pins_box.setFrame(rect(12., 88., SIDEBAR - 24., lines * 42.));
        let below = 88. + lines * 42. + 6.;
        ui.fresh.setFrame(rect(8., below, SIDEBAR - 16., 30.));
        let top = below + 38.;
        ui.scroll
            .setFrame(rect(8., top, SIDEBAR - 16., (h - top - 62.).max(0.)));
        ui.notice.setFrame(rect(14., h - 56., SIDEBAR - 28., 14.));
        ui.status.setFrame(rect(14., h - 34., SIDEBAR - 184., 16.));
        ui.addons_button.setFrame(rect(SIDEBAR - 72., h - 39., 28., 26.));
        ui.privacy_button.setFrame(rect(SIDEBAR - 102., h - 39., 28., 26.));
        ui.downloads_button.setFrame(rect(SIDEBAR - 132., h - 39., 28., 26.));
        let saved = ui.downloads_panel.frame().size;
        ui.downloads_panel.setFrame(rect(8., (h - 50. - saved.height).max(8.), saved.width, saved.height));
        let shield = ui.privacy.frame().size;
        ui.privacy.setFrame(rect(8., (h - 50. - shield.height).max(8.), shield.width, shield.height));
        let panel = ui.addons.frame().size;
        ui.addons.setFrame(rect(8., (h - 50. - panel.height).max(8.), panel.width, panel.height));
        ui.sleep.setFrame(rect(SIDEBAR - 42., h - 39., 28., 26.));
        ui.footer.setFrame(rect(SIDEBAR - 166., h - 42., 156., 32.));
        ui.card.setFrame(if hidden {
            rect(8., 40., w - 16., h - 48.)
        } else {
            rect(SIDEBAR, 8., w - SIDEBAR - 8., h - 16.)
        });
        let card = ui.card.frame();
        ui.find.setFrame(rect(card.origin.x + card.size.width - 312., card.origin.y + 12., 300., 36.));
        let width = (card.size.width - 48.).clamp(280., 580.);
        ui.palette.setFrame(rect(
            (card.origin.x + (card.size.width - width) / 2.).round(),
            card.origin.y + 84.,
            width,
            ui.palette.frame().size.height,
        ));
        self.sync_progress();
        self.layout_home();
        self.layout_split();
    }
    fn layout_home(&self) {
        let ui = self.ui();
        if ui.home.isHidden() {
            return;
        }
        let size = ui.card.bounds().size;
        let pill_width = (size.width - 96.).clamp(240., 620.);
        let x = ((size.width - pill_width) / 2.).round();
        let y = (size.height * 0.5 - 30.).round();
        // Lay the pond out again when the grid changes size.
        let (glyph_width, line_height) = ui.glyph;
        let columns = (size.width / glyph_width).ceil().max(1.) as usize;
        let rows = (size.height / line_height).ceil().max(1.) as usize;
        if ui.pond.borrow().as_ref().is_none_or(|p| (p.columns, p.rows) != (columns, rows)) {
            let cell = |value: f64, unit: f64| (value / unit).max(0.) as usize;
            let pond = pond::Pond::new(
                columns,
                rows,
                (cell(x - 28., glyph_width), cell(y - 34., line_height), cell(x + pill_width + 28., glyph_width), cell(y + 70., line_height)),
            );
            ui.water.setStringValue(&ns(&pond.water()));
            ui.water.setFrame(rect(0., 0., columns as f64 * glyph_width + 8., rows as f64 * line_height + 8.));
            let mut sprites = ui.sprites.borrow_mut();
            for old in sprites.drain(..) {
                old.removeFromSuperview();
            }
            for fish in &pond.fish {
                let label = NSTextField::labelWithString(&ns(fish.text()), self.mtm());
                label.setFont(Some(&ui.mono));
                label.setTextColor(Some(&ui::rgb(ui::AMBER, 0.9)));
                label.sizeToFit();
                label.setFrameOrigin(NSPoint::new((fish.x * glyph_width).round(), fish.row as f64 * line_height));
                label.setHidden(ui.water.isHidden());
                ui.home.addSubview_positioned_relativeTo(&label, NSWindowOrderingMode::Below, Some(&ui.home_pill));
                sprites.push(label);
            }
            drop(sprites);
            *ui.pond.borrow_mut() = Some(pond);
        }
        ui.home_pill.setFrame(rect(x, y, pill_width, 48.));
        ui.home_entry.setFrame(rect(20., 14., pill_width - 132., 20.));
        ui.home_go.setFrame(rect(pill_width - 100., 8., 92., 32.));
    }
}
fn build(
    m: MainThreadMarker,
    controller: &Controller,
    shared: Rc<Shared>,
    number: i64,
) -> Ui {
    let target: &AnyObject = controller;
    let all = NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable;
    let frame = rect(0., 0., 1180., 760.);
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(m),
            frame,
            NSWindowStyleMask::Titled
                | NSWindowStyleMask::Closable
                | NSWindowStyleMask::Resizable
                | NSWindowStyleMask::Miniaturizable
                | NSWindowStyleMask::FullSizeContentView,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    unsafe {
        window.setReleasedWhenClosed(false);
    }
    window.setContentMinSize(NSSize::new(760., 480.));
    window.setTitlebarAppearsTransparent(true);
    window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setMovableByWindowBackground(true);
    window.setAppearance(ui::appearance().as_deref());

    // Desktop blur with a mineral tint over it.
    let root = ui::flip(m, frame);
    let glass = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(m), frame);
    glass.setMaterial(if ui::light() { NSVisualEffectMaterial::UnderWindowBackground } else { NSVisualEffectMaterial::HUDWindow });
    glass.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    glass.setState(NSVisualEffectState::Active);
    glass.setAutoresizingMask(all);
    root.addSubview(&glass);
    let wash = ui::flip(m, frame);
    ui::paint(&wash, &ui::rgb(0x0f1216, 0.62), 0.);
    wash.setAutoresizingMask(all);
    root.addSubview(&wash);
    window.setContentView(Some(&root));

    let sidebar = ui::flip(m, rect(0., 0., SIDEBAR, frame.size.height));
    root.addSubview(&sidebar);
    let toggle = ui::icon_button(m, "sidebar.left", 14., "Toggle sidebar", target, sel!(toggleSidebar:));
    toggle.setFrame(rect(84., 5., 28., 24.));
    root.addSubview(&toggle);
    let back = ui::icon_button(m, "chevron.left", 13., "Back", target, sel!(back:));
    let forward = ui::icon_button(m, "chevron.right", 13., "Forward", target, sel!(forward:));
    let reload = ui::icon_button(m, "arrow.clockwise", 12.5, "Reload", target, sel!(reload:));
    for (slot, b) in [&back, &forward, &reload].into_iter().enumerate() {
        b.setFrame(rect(SIDEBAR - 96. + slot as f64 * 28., 5., 28., 24.));
        sidebar.addSubview(b);
    }

    let address_pill = ui::flip(m, rect(12., 42., SIDEBAR - 24., 34.));
    ui::glass(m, &address_pill, 17., &ui::rgb(ui::WHITE, 0.08));
    let glass_icon = ui::icon(m, "magnifyingglass", 12., &ui::rgb(ui::FROST, 0.5));
    glass_icon.setFrame(rect(9., 9., 16., 16.));
    address_pill.addSubview(&glass_icon);
    let entry = ui::input(m, "Search or type a URL", 13.);
    entry.setFrame(rect(30., 8., SIDEBAR - 24. - 40., 18.));
    unsafe {
        entry.setTarget(Some(target));
        entry.setAction(Some(sel!(go:)));
        entry.setDelegate(Some(ProtocolObject::from_ref(controller)));
    }
    address_pill.addSubview(&entry);
    sidebar.addSubview(&address_pill);

    let pins_box = ui::flip(m, rect(12., 88., SIDEBAR - 24., 84.));
    sidebar.addSubview(&pins_box);

    let fresh = ui::Row::new(m, rect(8., 178., SIDEBAR - 16., 30.), 0, 8., 0., target, sel!(newTab:));
    let plus = ui::icon(m, "plus", 12., &ui::rgb(ui::FROST, 0.7));
    plus.setFrame(rect(9., 7., 18., 16.));
    fresh.addSubview(&plus);
    let fresh_label = ui::label(m, "New tab", 12.5, ui::REGULAR, &ui::rgb(ui::FROST, 0.8));
    fresh_label.setFrame(rect(34., 7., 120., 16.));
    fresh.addSubview(&fresh_label);
    let hint = ui::label(m, "⌘T", 11., ui::REGULAR, &ui::rgb(ui::FROST, 0.35));
    hint.setAlignment(NSTextAlignment::Right);
    hint.setFrame(rect(SIDEBAR - 16. - 46., 8., 36., 14.));
    fresh.addSubview(&hint);
    sidebar.addSubview(&fresh);

    let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(m), rect(8., 218., SIDEBAR - 16., 300.));
    scroll.setDrawsBackground(false);
    scroll.setHasVerticalScroller(true);
    scroll.setAutohidesScrollers(true);
    scroll.setScrollerStyle(NSScrollerStyle::Overlay);
    let list = ui::flip(m, rect(0., 0., SIDEBAR - 16., 10.));
    scroll.setDocumentView(Some(&list));
    sidebar.addSubview(&scroll);

    let notice = ui::label(m, "", 10.5, ui::REGULAR, &ui::rgb(ui::AMBER, 0.95));
    sidebar.addSubview(&notice);
    let status = ui::label(m, "", 11.5, ui::REGULAR, &ui::rgb(ui::FROST, 0.55));
    sidebar.addSubview(&status);
    let sleep = ui::icon_button(
        m,
        "moon.zzz",
        13.,
        "Sleep background tabs. Unsaved work in them may be lost.",
        target,
        sel!(sleepOthers:),
    );
    sleep.setAccessibilityLabel(Some(&ns("Sleep background tabs")));
    // The four footer buttons sit together in one capsule of glass.
    let footer = ui::flip(m, rect(0., 0., 156., 32.));
    ui::glass(m, &footer, 16., &ui::rgb(ui::WHITE, 0.06));
    let gear = ui::icon_button(m, "gearshape", 13., "Settings", target, sel!(openSettings:));
    gear.setFrame(rect(4., 3., 28., 26.));
    footer.addSubview(&gear);
    sidebar.addSubview(&footer);
    sidebar.addSubview(&sleep);

    let card = ui::flip(m, rect(SIDEBAR, 8., 800., 700.));
    ui::paint(&card, &ui::rgb(0x0a141b, 0.58), 16.);
    ui::stroke(&card, &ui::rgb(ui::WHITE, 0.12), 1.);
    if let Some(l) = card.layer() {
        l.setMasksToBounds(true);
    }
    root.addSubview(&card);
    let home = ui::flip(m, card.bounds());
    home.setAutoresizingMask(all);
    let font = NSFont::monospacedSystemFontOfSize_weight(11., ui::REGULAR);
    let glyph = (
        font.maximumAdvancement().width.max(1.),
        (font.ascender() - font.descender() + font.leading()).ceil().max(1.),
    );
    let water = NSTextField::labelWithString(&ns(""), m);
    water.setFont(Some(&font));
    water.setTextColor(Some(&ui::rgb(ui::MIST, 0.38)));
    water.setMaximumNumberOfLines(0);
    water.setLineBreakMode(NSLineBreakMode::ByClipping);
    home.addSubview(&water);
    let home_pill = ui::flip(m, rect(0., 0., 400., 48.));
    ui::glass(m, &home_pill, 24., &ui::rgb(0x1e343b, 0.8));
    let home_entry = ui::input(m, "Search or type a URL", 15.);
    unsafe {
        home_entry.setTarget(Some(target));
        home_entry.setAction(Some(sel!(homeGo:)));
    }
    home_pill.addSubview(&home_entry);
    let home_go = ui::Row::new(m, rect(0., 0., 92., 32.), 0, 16., 0.1, target, sel!(homeGo:));
    let go_icon = ui::icon(m, "magnifyingglass", 11.5, &ui::rgb(ui::FROST, 0.9));
    go_icon.setFrame(rect(13., 8., 16., 16.));
    home_go.addSubview(&go_icon);
    let go_label = ui::label(m, "Search", 12.5, ui::MEDIUM, &ui::rgb(ui::FROST, 0.95));
    go_label.setFrame(rect(33., 8., 54., 16.));
    home_go.addSubview(&go_label);
    home_pill.addSubview(&home_go);
    home.addSubview(&home_pill);
    card.addSubview(&home);

    let addons_button = ui::icon_button(m, "puzzlepiece.extension", 13., "Add-ons: extensions and autofill", target, sel!(toggleAddons:));
    sidebar.addSubview(&addons_button);
    let addons = ui::flip(m, rect(8., 0., 336., 200.));
    ui::glass(m, &addons, 24., &ui::rgb(0x13262e, 0.97));
    addons.setHidden(true);
    let privacy_button = ui::icon_button(m, "shield.lefthalf.filled", 13., "Privacy: mode, blocking and data", target, sel!(togglePrivacy:));
    sidebar.addSubview(&privacy_button);
    let privacy = ui::flip(m, rect(8., 0., 336., 200.));
    ui::glass(m, &privacy, 24., &ui::rgb(0x13262e, 0.97));
    privacy.setHidden(true);
    let downloads_button = ui::icon_button(m, "arrow.down.circle", 13., "Downloads", target, sel!(toggleDownloads:));
    sidebar.addSubview(&downloads_button);
    let downloads_panel = ui::flip(m, rect(8., 0., 336., 80.));
    ui::glass(m, &downloads_panel, 24., &ui::rgb(0x13262e, 0.97));
    downloads_panel.setHidden(true);
    let progress = ui::flip(m, rect(0., 0., 10., 2.));
    ui::paint(&progress, &ui::rgb(ui::MIST, 1.0), 1.);
    progress.setHidden(true);
    root.addSubview(&progress);
    let find = ui::flip(m, rect(0., 0., 300., 36.));
    ui::glass(m, &find, 14., &ui::rgb(0x13262e, 0.97));
    let find_icon = ui::icon(m, "magnifyingglass", 12., &ui::rgb(ui::MIST, 1.0));
    find_icon.setFrame(rect(10., 10., 16., 16.));
    find.addSubview(&find_icon);
    let find_input = ui::input(m, "Find in page", 13.);
    find_input.setFrame(rect(32., 9., 256., 18.));
    unsafe {
        find_input.setTarget(Some(target));
        find_input.setAction(Some(sel!(findEnter:)));
        find_input.setDelegate(Some(ProtocolObject::from_ref(controller)));
    }
    find.addSubview(&find_input);
    find.setHidden(true);
    root.addSubview(&find);
    let palette = ui::flip(m, rect(0., 0., 560., 50.));
    ui::glass(m, &palette, 18., &ui::rgb(0x13262e, 0.97));
    let palette_icon = ui::icon(m, "command", 13., &ui::rgb(ui::MIST, 1.0));
    palette_icon.setFrame(rect(16., 16., 18., 18.));
    palette.addSubview(&palette_icon);
    let palette_input = ui::input(m, "Search tabs, history and the web", 15.);
    palette_input.setFrame(rect(44., 15., 500., 20.));
    palette_input.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
    unsafe {
        palette_input.setTarget(Some(target));
        palette_input.setAction(Some(sel!(paletteEnter:)));
        palette_input.setDelegate(Some(ProtocolObject::from_ref(controller)));
    }
    palette.addSubview(&palette_input);
    palette.setHidden(true);
    root.addSubview(&addons);
    root.addSubview(&privacy);
    root.addSubview(&downloads_panel);
    root.addSubview(&palette);
    let shield = ui::icon(m, "checkmark.shield", 12.5, &ui::rgb(ui::MIST, 1.0));
    shield.setFrame(rect(SIDEBAR - 96., 12., 0., 0.));
    shield.setToolTip(Some(&ns(
        "Shields on: tracker blocking, cross-site tracking prevention, HTTPS upgrade, link-tracking removal, fraud warnings. Logins stay in this profile only.",
    )));
    shield.setAccessibilityLabel(Some(&ns("Privacy protections are on")));
    address_pill.addSubview(&shield);
    shield.setFrame(rect(SIDEBAR - 24. - 24., 9., 16., 16.));
    let star = ui::icon_button(m, "star", 11.5, "Add to favourites", target, sel!(toggleFavourite:));
    star.setFrame(rect(SIDEBAR - 24. - 50., 6., 22., 22.));
    star.setHidden(true);
    address_pill.addSubview(&star);
    let reader = reader::Reader::new(m, target, &address_pill);
    entry.setFrame(rect(30., 8., SIDEBAR - 24. - 110., 18.));

    Ui {
        shared,
        number,
        gone: Cell::new(false),
        revealed: Cell::new(false),
        ext_windows: Default::default(),
        window,
        root,
        entry,
        active: Cell::new(0),
        views: Default::default(),
        ids: Default::default(),
        sidebar,
        card,
        home,
        home_pill,
        home_entry,
        home_go,
        scene: RefCell::new(None),
        scene_still: Cell::new(false),
        water,
        sprites: Default::default(),
        mono: font,
        glyph,
        pond: RefCell::new(None),
        timer: RefCell::new(None),
        palette,
        palette_input,
        hits: Default::default(),
        hit_rows: Default::default(),
        pick: Cell::new(0),
        privacy,
        privacy_button,
        star,
        reader,
        downloads_panel,
        downloads_button,
        footer,
        palette_typed: Cell::new(false),
        suggesting: Cell::new(false),
        armed: Default::default(),
        addons,
        addons_button,
        pins_box,
        fresh,
        progress,
        last_used: Default::default(),
        states: Default::default(),
        find,
        find_input,
        scroll,
        list,
        rows: Default::default(),
        blank: Default::default(),
        groups: Default::default(),
        collapsed: Default::default(),
        status,
        notice,
        sleep,
        back,
        forward,
        sidebar_hidden: Cell::new(false),
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let start = Instant::now();
    // FIS_DEBUG_TIMING prints how long each stage of launch took, in lab builds.
    let timing = lab("FIS_DEBUG_TIMING").is_some();
    let mark = |label: &str| {
        if timing {
            eprintln!("launch {:>6.1} ms  {label}", start.elapsed().as_secs_f64() * 1000.);
        }
    };
    let m = MainThreadMarker::new().unwrap();
    let app = NSApplication::sharedApplication(m);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    menu::install(&app, m, false);
    mark("app and menu");
    let rule = rules(m)?;
    mark("built-in rules");
    // The command-line modes are measurement tools too.
    let args: Vec<String> = if cfg!(feature = "lab") { std::env::args().skip(1).collect() } else { Vec::new() };
    if args.first().map(String::as_str) == Some("--site-smoke") {
        return Ok(sites::run(m, &rule)?);
    }
    if args.first().map(String::as_str) == Some("--scan") {
        app.finishLaunching();
        return Ok(scan::run(m, &rule, &args[1..])?);
    }
    if args.first().map(String::as_str) == Some("--probe") {
        app.finishLaunching();
        probe::run(m, &rule, &args[1..])?;
        if args
            .get(1)
            .is_some_and(|s| matches!(s.as_str(), "write" | "quick-quit"))
        {
            app.terminate(None);
        }
        return Ok(());
    }
    let benchmark = args.first().is_some_and(|a| a == "--benchmark");
    let audit_idle = args.first().is_some_and(|s| s == "--idle-audit");
    let db = if audit_idle {
        Connection::open_in_memory()?
    } else if benchmark {
        bench::seed(args.get(1).ok_or("missing fixture port")?.parse()?)?
    } else {
        let directory = std::path::PathBuf::from(NSHomeDirectory().to_string())
            .join("Library/Application Support/fis");
        std::fs::create_dir_all(&directory)?;
        Connection::open(directory.join("session.sqlite3"))?
    };
    store::initialize(&db)?;
    mark("database");
    settings::load(&db)?;
    agent::sync(&db);
    // Private mode asks pages and servers for US English, the most common setting, instead
    // of the user's own languages. This is for this run of fis only and is never saved.
    if settings::get().mode == 2 {
        let languages = NSArray::from_retained_slice(&[ns("en-US"), ns("en")]);
        let defaults = NSUserDefaults::standardUserDefaults();
        let name = unsafe { NSArgumentDomain };
        // Command-line defaults already live in this domain, so they are kept alongside.
        let entry: Retained<NSMutableDictionary<NSString, AnyObject>> = NSMutableDictionary::new();
        let existing = defaults.volatileDomainForName(name);
        entry.addEntriesFromDictionary(&existing);
        unsafe { entry.setObject_forKey(&*Retained::into_super(Retained::into_super(languages)), ProtocolObject::from_ref(&*ns("AppleLanguages"))) };
        defaults.removeVolatileDomainForName(name);
        unsafe { defaults.setVolatileDomain_forName(&entry, name) };
    }
    if settings::get().startup == 1 {
        store::start_fresh(&db)?;
    }
    ui::set_light(match settings::get().look {
        1 => true,
        // The system is dark when this default says so, and light when it is absent.
        2 => NSUserDefaults::standardUserDefaults().stringForKey(&ns("AppleInterfaceStyle")).is_none_or(|s| s.to_string() != "Dark"),
        _ => false,
    });
    mark("settings");
    raise_shields(m)?;
    mark("tracker rules");
    let shared = Rc::new(shared(m, db, rule));
    let mut opened: Vec<Retained<Controller>> = Vec::new();
    for number in store::windows(&shared.db)? {
        opened.push(windows::make(m, &shared, number));
    }
    mark("windows made");
    for window in opened.iter().rev() {
        window.reveal(None);
    }
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
    mark("windows on screen");
    let controller = opened[0].clone();
    menu::install(&app, m, true);
    if let Some(bar) = app.mainMenu() {
        for menu in [&shared.fav_menu, &shared.extension_menu] {
            let item = NSMenuItem::new(m);
            item.setSubmenu(Some(menu));
            bar.addItem(&item);
        }
        // Settings sits in the application menu, where macOS users look for it.
        if let Some(first) = bar.itemAtIndex(0).and_then(|i| i.submenu()) {
            unsafe { first.insertItemWithTitle_action_keyEquivalent_atIndex(&ns("Settings\u{2026}"), Some(sel!(openSettings:)), &ns(","), 0) };
            first.insertItem_atIndex(&NSMenuItem::separatorItem(m), 1);
            // Quit goes through the window code so "When fis quits" can run first.
            for item in first.itemArray().iter() {
                if item.keyEquivalent().to_string() == "q" {
                    unsafe { item.setAction(Some(sel!(quitApp:))) };
                }
            }
        }
    }
    // Once a minute, sleep background tabs that have been idle past the chosen time.
    let idle = RcBlock::new(|_: std::ptr::NonNull<NSTimer>| with_app(|w| w.sleep_idle()));
    unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(60.0, true, &idle) };
    let trim = RcBlock::new(|_: std::ptr::NonNull<NSTimer>| with_app(|w| w.trim_awake()));
    unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(5.0, true, &trim) };
    // Measurement runs keep the original, extension-free configuration.
    // FIS_NO_EXTENSIONS=1 starts without them, to measure what they cost.
    if !benchmark && !audit_idle && lab("FIS_NO_EXTENSIONS").is_none() {
        controller.start_extensions();
    }
    mark("extensions");
    app.setDelegate(Some(ProtocolObject::from_ref(&*controller)));
    let _pressure_source = pressure::observe(controller.ui().notice.clone());
    // Community blocklists first: reuse compiled ones, fetch missing or week-old ones.
    if !benchmark && !audit_idle && settings::get().block {
        let now = unsafe { NSDate::date().timeIntervalSince1970() } as i64;
        lists::start(m, &shared.db, now);
    }
    mark("blocklists");
    // Later windows first, so the first window ends up in front.
    for window in opened.iter().rev() {
        window.present(None);
    }
    mark("windows shown");
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
    // FIS_DEBUG_ACTION=<n> presses the nth extension button 5 and 12 seconds after launch.
    if let Some(index) = lab("FIS_DEBUG_ACTION").and_then(|v| v.parse::<usize>().ok()) {
        // Twice, because some extensions ignore a press that arrives while they start.
        for delay in [5.0, 12.0] {
            let this = controller.clone();
            let press = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| this.run_extension(index));
            unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(delay, false, &press) };
        }
    }
    if let Some(wanted) = lab("FIS_DEBUG_OPEN")
        && let Some((index, path)) = wanted.split_once(':')
        && let Ok(index) = index.parse::<usize>()
    {
        let this = controller.clone();
        let path = path.to_owned();
        let open = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| this.debug_open(index, &path));
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(4.0, false, &open) };
    }
    daily::watch_full_screen(controller.mtm());
    // FIS_DEBUG_SNAP=<seconds>|<folder> writes Retina PNGs of the visible pages after that
    // long: the tab in front, its split partner and any reading view, for sharp pictures.
    if let Some((wait, dir)) = lab("FIS_DEBUG_SNAP").and_then(|v| v.split_once('|').map(|(a, b)| (a.to_owned(), b.to_owned())))
        && let Ok(wait) = wait.parse::<f64>()
    {
        let this = controller.clone();
        let snap = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| this.debug_snapshots(&dir));
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(wait, false, &snap) };
    }
    // FIS_DEBUG_FILE=<path> opens a file fis can already read, as File > Open File would.
    if let Some(path) = lab("FIS_DEBUG_FILE") {
        let this = controller.clone();
        let open = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| this.debug_open_file(&path));
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(3.0, false, &open) };
    }
    // FIS_DEBUG_TASK=<text> gives agents a task, as File > Ask an Agent would.
    if let Some(text) = lab("FIS_DEBUG_TASK") {
        let this = controller.clone();
        let give = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| this.queue_task(text.clone()));
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(4.0, false, &give) };
    }
    // FIS_DEBUG_VAULT=<folder> uses a folder fis can already reach as the notes folder,
    // as Settings would after choosing it, so the Obsidian notes can be checked.
    if let Some(path) = lab("FIS_DEBUG_VAULT") {
        let url = NSURL::fileURLWithPath(&ns(&path));
        if let Ok(data) = url.bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(NSURLBookmarkCreationOptions::WithSecurityScope, None, None) {
            let _ = store::set_blob(&controller.ui().db, "obsidian", &data.to_vec());
        }
    }
    split::watch_clicks(controller.mtm());
    // FIS_DEBUG_READER=<seconds>|<script> runs a script in the reading view in front.
    if let Some((wait, code)) = lab("FIS_DEBUG_READER").and_then(|v| v.split_once('|').map(|(a, b)| (a.to_owned(), b.to_owned())))
        && let Ok(wait) = wait.parse::<f64>()
    {
        let this = controller.clone();
        let run = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| {
            if let Some(view) = this.front_reader() {
                let done = RcBlock::new(|value: *mut AnyObject, error: *mut NSError| {
                    let value = unsafe { value.as_ref() }.and_then(|v| v.downcast_ref::<NSString>()).map(|v| v.to_string()).unwrap_or_default();
                    let error = unsafe { error.as_ref() }.map(|e| e.localizedDescription().to_string()).unwrap_or_default();
                    eprintln!("reader script: {value} {error}");
                });
                unsafe { view.evaluateJavaScript_completionHandler(&ns(&code), Some(&done)) };
            }
        });
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(wait, false, &run) };
    }
    // FIS_DEBUG_PAGE=<seconds>|<script> runs a script in the tab in front after that long,
    // the way a click would, for checking page features such as full screen.
    if let Some((wait, code)) = lab("FIS_DEBUG_PAGE").and_then(|v| v.split_once('|').map(|(a, b)| (a.to_owned(), b.to_owned())))
        && let Ok(wait) = wait.parse::<f64>()
    {
        let this = controller.clone();
        let run = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| {
            if let Some(view) = this.active_view() {
                // The result is printed, so a check can read what the page says.
                let print = RcBlock::new(|value: *mut AnyObject, _: *mut NSError| {
                    if let Some(s) = unsafe { value.as_ref() }.and_then(|v| v.downcast_ref::<NSString>()) {
                        eprintln!("page: {s}");
                    }
                });
                unsafe { view.evaluateJavaScript_completionHandler(&ns(&code), Some(&print)) };
            }
        });
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(wait, false, &run) };
    }
    // FIS_DEBUG_SETTINGS=<n> opens Settings at section n, then walks through every
    // section after that, two seconds each, so each can be captured.
    if let Some(first) = lab("FIS_DEBUG_SETTINGS").and_then(|v| v.parse::<usize>().ok()) {
        let this = controller.clone();
        let step = Cell::new(first);
        let walk = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| {
            this.show_settings_at(step.get());
            step.set(step.get() + 1);
        });
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(3.0, true, &walk) };
    }
    // FIS_DEBUG_SEND=<action>@<seconds>,... sends menu actions after those delays,
    // for checking features without clicking.
    if let Some(list) = lab("FIS_DEBUG_SEND") {
        for item in list.split(',') {
            let Some((action, wait)) = item.split_once('@') else { continue };
            let Ok(wait) = wait.parse::<f64>() else { continue };
            let Ok(name) = std::ffi::CString::new(action) else { continue };
            let selector = objc2::runtime::Sel::register(&name);
            let this = controller.clone();
            let send = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| unsafe {
                NSApplication::sharedApplication(this.mtm()).sendAction_to_from(selector, Some(&this), None);
            });
            unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(wait, false, &send) };
        }
    }
    // FIS_DEBUG_WAKE=<seconds> visits every tab once, that many seconds apart, so a
    // measurement can load a whole session.
    if let Some(gap) = lab("FIS_DEBUG_WAKE").and_then(|v| v.parse::<f64>().ok()) {
        let this = controller.clone();
        let next = Cell::new(0usize);
        let visit = RcBlock::new(move |timer: std::ptr::NonNull<NSTimer>| {
            let ids = this.ui().ids.borrow().clone();
            match ids.get(next.get()) {
                Some(id) => this.show(*id),
                None => unsafe { timer.as_ref().invalidate() },
            }
            next.set(next.get() + 1);
        });
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(gap.max(0.5), true, &visit) };
    }
    // FIS_DEBUG_TAB=<seconds> prints the visible text of the active tab after that long.
    if let Some(wait) = lab("FIS_DEBUG_TAB").and_then(|v| v.parse::<f64>().ok()) {
        let this = controller.clone();
        let read = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| {
            let report = RcBlock::new(|value: *mut AnyObject, _: *mut NSError| {
                let text = unsafe { value.as_ref() }
                    .and_then(|v| v.downcast_ref::<NSString>())
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                eprintln!("active tab:\n{text}");
            });
            if let Some(v) = this.active_view() {
                unsafe {
                    v.evaluateJavaScript_completionHandler(
                        &ns(&format!("location.href + '\\n' + document.title + '\\n' + document.body.innerText.slice(0, {})", lab("FIS_DEBUG_CHARS").and_then(|v| v.parse::<usize>().ok()).unwrap_or(900))),
                        Some(&report),
                    );
                }
            }
        });
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(wait, false, &read) };
    }
    if audit_idle {
        println!("app_pid,{}", std::process::id());
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(12.0));
        println!("sample,blank_idle");
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(15.0));
        println!("complete,1");
        return Ok(());
    }
    if benchmark {
        return Ok(bench::measure(
            &controller,
            start,
            args.get(2).map(|s| s.parse()).transpose()?.unwrap_or(0),
        )?);
    }
    app.run();
    Ok(())
}
#[test]
fn typed_text_becomes_an_address_or_a_search() {
    let text = |input: &str| {
        resolve(input)
            .and_then(|u| u.absoluteString())
            .map(|s| s.to_string())
    };
    assert_eq!(text("github.com").as_deref(), Some("https://github.com"));
    assert_eq!(text("http://example.com/a").as_deref(), Some("https://example.com/a"));
    assert_eq!(text("localhost:8000/x").as_deref(), Some("http://localhost:8000/x"));
    assert_eq!(
        text("rust & webkit").as_deref(),
        Some("https://duckduckgo.com/?q=rust%20%26%20webkit")
    );
    assert_eq!(text("fis").as_deref(), Some("https://duckduckgo.com/?q=fis"));
    assert_eq!(text("  "), None);
}
