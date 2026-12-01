//! WebExtension host built on WebKit's public WKWebExtension API.
//!
//! Each login profile gets its own extension controller, bound to that profile's website
//! data store. An extension is loaded into every profile with separate storage, so a
//! password manager unlocked in Work stays locked in Personal. Private tabs get no
//! controller at all.
use super::*;
use std::path::{Path, PathBuf};

type Done = block2::DynBlock<dyn Fn(*mut NSError)>;
type Reply = block2::DynBlock<dyn Fn(*mut AnyObject, *mut NSError)>;
/// The companion app Bitwarden's Safari code path talks to.
const BITWARDEN: &str = "com.bitwarden.desktop";
const NATIVE: &str = "nativeMessaging";
type TabObject = ProtocolObject<dyn WKWebExtensionTab>;
type WindowObject = ProtocolObject<dyn WKWebExtensionWindow>;

pub struct Host {
    pub controller: Retained<WKWebExtensionController>,
    pub contexts: Vec<Retained<WKWebExtensionContext>>,
}
pub struct Installed {
    pub path: PathBuf,
    pub name: String,
}
/// A tab as extensions see it. It finds its window each time it is asked, so it stays
/// right when the tab moves between windows.
pub struct TabState {
    id: i64,
    profile: String,
}
define_class!(
    #[unsafe(super=NSObject)]
    #[thread_kind=MainThreadOnly]
    #[name="FisExtensionTab"]
    #[ivars=TabState]
    pub struct ExtTab;
    unsafe impl NSObjectProtocol for ExtTab {}
    unsafe impl WKWebExtensionTab for ExtTab {
        #[unsafe(method_id(windowForWebExtensionContext:))]
        unsafe fn window(&self, _: &WKWebExtensionContext) -> Option<Retained<WindowObject>> {
            let state = self.ivars();
            owner_of(state.id).and_then(|o| o.extension_window(&state.profile))
        }
        #[unsafe(method(indexInWindowForWebExtensionContext:))]
        unsafe fn index(&self, _: &WKWebExtensionContext) -> NSUInteger {
            let state = self.ivars();
            owner_of(state.id).map_or(0, |o| o.profile_tabs(&state.profile).iter().position(|id| *id == state.id).unwrap_or(0))
        }
        #[unsafe(method_id(webViewForWebExtensionContext:))]
        unsafe fn view(&self, _: &WKWebExtensionContext) -> Option<Retained<WKWebView>> {
            self.live()
        }
        #[unsafe(method_id(titleForWebExtensionContext:))]
        unsafe fn title(&self, _: &WKWebExtensionContext) -> Option<Retained<NSString>> {
            self.row().map(|(_, title)| ns(&title))
        }
        #[unsafe(method_id(urlForWebExtensionContext:))]
        unsafe fn url(&self, _: &WKWebExtensionContext) -> Option<Retained<NSURL>> {
            self.live()
                .and_then(|v| unsafe { v.URL() })
                .or_else(|| self.row().and_then(|(url, _)| NSURL::URLWithString(&ns(&url))))
        }
        #[unsafe(method(isSelectedForWebExtensionContext:))]
        unsafe fn selected(&self, _: &WKWebExtensionContext) -> bool {
            owner_of(self.ivars().id).is_some_and(|o| o.ui().active.get() == self.ivars().id)
        }
        #[unsafe(method(isLoadingCompleteForWebExtensionContext:))]
        unsafe fn loaded(&self, _: &WKWebExtensionContext) -> bool {
            self.live().is_none_or(|v| unsafe { !v.isLoading() })
        }
        #[unsafe(method(activateForWebExtensionContext:completionHandler:))]
        unsafe fn activate(&self, _: &WKWebExtensionContext, done: &Done) {
            if let Some(owner) = owner_of(self.ivars().id) {
                owner.show(self.ivars().id);
            }
            done.call((std::ptr::null_mut(),));
        }
        #[unsafe(method(closeForWebExtensionContext:completionHandler:))]
        unsafe fn close(&self, _: &WKWebExtensionContext, done: &Done) {
            if let Some(owner) = owner_of(self.ivars().id) {
                owner.close(self.ivars().id);
            }
            done.call((std::ptr::null_mut(),));
        }
        #[unsafe(method(loadURL:forWebExtensionContext:completionHandler:))]
        unsafe fn load(&self, url: &NSURL, _: &WKWebExtensionContext, done: &Done) {
            let state = self.ivars();
            let Some(owner) = owner_of(state.id) else {
                return done.call((std::ptr::null_mut(),));
            };
            let v = owner.ensure(state.id, &state.profile, None);
            // An extension may send a tab to its own pages or to the web, nothing else.
            let text = url.absoluteString().map(|s| s.to_string()).unwrap_or_default();
            if text.starts_with("webkit-extension://") || address(&text).is_some() {
                unsafe { v.loadRequest(&NSURLRequest::requestWithURL(url)) };
            }
            done.call((std::ptr::null_mut(),));
        }
        #[unsafe(method(reloadFromOrigin:forWebExtensionContext:completionHandler:))]
        unsafe fn reload(&self, origin: bool, _: &WKWebExtensionContext, done: &Done) {
            if let Some(v) = self.live() {
                unsafe {
                    if origin { v.reloadFromOrigin(); } else { v.reload(); }
                }
            }
            done.call((std::ptr::null_mut(),));
        }
    }
);
impl ExtTab {
    fn live(&self) -> Option<Retained<WKWebView>> {
        owner_of(self.ivars().id)?.ui().views.borrow().get(&self.ivars().id).cloned()
    }
    fn row(&self) -> Option<(String, String)> {
        owner_of(self.ivars().id)?
            .ui()
            .db
            .query_row("SELECT url,title FROM all_tabs WHERE id=?", [self.ivars().id], |r| Ok((r.get(0)?, r.get(1)?)))
            .ok()
    }
}
pub struct WindowState {
    profile: String,
    owner: Retained<Controller>,
}
define_class!(
    #[unsafe(super=NSObject)]
    #[thread_kind=MainThreadOnly]
    #[name="FisExtensionWindow"]
    #[ivars=WindowState]
    pub struct ExtWindow;
    unsafe impl NSObjectProtocol for ExtWindow {}
    unsafe impl WKWebExtensionWindow for ExtWindow {
        #[unsafe(method_id(tabsForWebExtensionContext:))]
        unsafe fn tabs(&self, _: &WKWebExtensionContext) -> Retained<NSArray<TabObject>> {
            let state = self.ivars();
            let tabs: Vec<Retained<TabObject>> = state
                .owner
                .profile_tabs(&state.profile)
                .into_iter()
                .map(|id| ProtocolObject::from_retained(state.owner.extension_tab(id, &state.profile)))
                .collect();
            NSArray::from_retained_slice(&tabs)
        }
        #[unsafe(method_id(activeTabForWebExtensionContext:))]
        unsafe fn active(&self, _: &WKWebExtensionContext) -> Option<Retained<TabObject>> {
            let state = self.ivars();
            let id = state.owner.ui().active.get();
            state
                .owner
                .profile_tabs(&state.profile)
                .contains(&id)
                .then(|| ProtocolObject::from_retained(state.owner.extension_tab(id, &state.profile)))
        }
        #[unsafe(method(windowTypeForWebExtensionContext:))]
        unsafe fn kind(&self, _: &WKWebExtensionContext) -> WKWebExtensionWindowType {
            WKWebExtensionWindowType::Normal
        }
        #[unsafe(method(windowStateForWebExtensionContext:))]
        unsafe fn state(&self, _: &WKWebExtensionContext) -> WKWebExtensionWindowState {
            WKWebExtensionWindowState::Normal
        }
        #[unsafe(method(isPrivateForWebExtensionContext:))]
        unsafe fn private(&self, _: &WKWebExtensionContext) -> bool {
            false
        }
        #[unsafe(method(frameForWebExtensionContext:))]
        unsafe fn frame(&self, _: &WKWebExtensionContext) -> NSRect {
            self.ivars().owner.ui().window.frame()
        }
        #[unsafe(method(focusForWebExtensionContext:completionHandler:))]
        unsafe fn focus(&self, _: &WKWebExtensionContext, done: &Done) {
            self.ivars().owner.ui().window.makeKeyAndOrderFront(None);
            done.call((std::ptr::null_mut(),));
        }
    }
);
thread_local! {
    /// Controllers by profile, read when a page is created.
    pub static CONTROLLERS: RefCell<HashMap<String, Retained<WKWebExtensionController>>> = RefCell::new(HashMap::new());
}
/// Host tracing for compatibility work, enabled with FIS_DEBUG=1.
pub fn trace(text: impl FnOnce() -> String) {
    if lab("FIS_DEBUG").is_some() {
        eprintln!("ext: {}", text());
    }
}
/// With FIS_DEBUG=1, print what an extension popup rendered a few seconds after it opens.
fn probe_popup(action: &WKWebExtensionAction) {
    if lab("FIS_DEBUG").is_none() {
        return;
    }
    let Some(page) = (unsafe { action.popupWebView() }) else {
        return trace(|| "no popup web view".into());
    };
    let report = RcBlock::new(|value: *mut AnyObject, error: *mut NSError| {
        let text = unsafe { value.as_ref() }
            .and_then(|v| v.downcast_ref::<NSString>())
            .map(|s| s.to_string());
        eprintln!("popup: {text:?} {:?}", unsafe { error.as_ref() }.map(|e| e.localizedDescription().to_string()));
    });
    let probe = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| unsafe {
        eprintln!("popup state: loading={} url={:?}", page.isLoading(), page.URL().and_then(|u| u.absoluteString()).map(|s| s.to_string()));
        page.evaluateJavaScript_completionHandler(
            &ns("navigator.userAgent + ' || ' + location.href + ' || ' + document.readyState + ' || ' + document.title + ' || ' + document.body.innerText.slice(0, 600)"),
            Some(&report),
        );
    });
    unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(6.0, false, &probe) };
}
/// The origin an extension's pages use. A new install gets a random one, so a website
/// cannot guess it to find out which extensions are installed; it is kept beside the
/// extension so its storage survives relaunches. Installs from before this keep the
/// origin they already had, because changing it would lose their stored data.
fn extension_origin(identifier: &str, new: bool) -> String {
    let file = library().join(format!(".{identifier}.origin"));
    if let Ok(text) = std::fs::read_to_string(&file) {
        let text = text.trim();
        let id = text.strip_prefix("webkit-extension://fis-").and_then(|r| r.strip_suffix('/')).unwrap_or("");
        if (16..=32).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return text.to_owned();
        }
    }
    let origin = match (new, random_hex()) {
        (true, Some(hex)) => format!("webkit-extension://fis-{hex}/"),
        _ => stable_origin(identifier),
    };
    let _ = std::fs::write(&file, &origin);
    origin
}
fn random_hex() -> Option<String> {
    use std::io::Read;
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes)).ok()?;
    Some(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
/// The origin installs from before random origins were given, derived from the folder name.
fn stable_origin(identifier: &str) -> String {
    let hash = identifier
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3));
    format!("webkit-extension://fis-{hash:016x}/")
}
/// A sidebar-sized name: the product, without its tagline.
pub fn short_name(name: &str) -> String {
    let mut text = name;
    for cut in [" \u{2013} ", " - ", ": ", " Password Manager", " | "] {
        if let Some(at) = text.find(cut) {
            text = &text[..at];
        }
    }
    text.trim().to_owned()
}
fn wants_companion(extension: &WKWebExtension) -> bool {
    unsafe { extension.optionalPermissions() }
        .allObjects()
        .iter()
        .any(|p| p.to_string() == NATIVE)
}
fn library() -> PathBuf {
    PathBuf::from(NSHomeDirectory().to_string()).join("Library/Application Support/fis/Extensions")
}
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else if from.is_file() {
        std::fs::copy(from, to)?;
    }
    Ok(())
}
fn strings<T: objc2::Message>(set: &NSSet<T>, text: impl Fn(&T) -> String) -> Vec<String> {
    let mut all: Vec<String> = set.allObjects().iter().map(|item| text(&item)).collect();
    all.sort();
    all
}
impl Controller {
    /// This window's tabs in a profile, in sidebar order.
    pub fn profile_tabs(&self, profile: &str) -> Vec<i64> {
        let number = self.ui().number;
        store::tabs(&self.ui().db)
            .unwrap_or_default()
            .into_iter()
            .filter(|t| t.profile == profile && t.window == number)
            .map(|t| t.id)
            .collect()
    }
    pub fn extension_tab(&self, id: i64, profile: &str) -> Retained<ExtTab> {
        let ui = self.ui();
        if let Some(tab) = ui.extension_tabs.borrow().get(&id) {
            return tab.clone();
        }
        let this = ExtTab::alloc(self.mtm()).set_ivars(TabState { id, profile: profile.to_owned() });
        let tab: Retained<ExtTab> = unsafe { msg_send![super(this), init] };
        ui.extension_tabs.borrow_mut().insert(id, tab.clone());
        tab
    }
    /// This window as extensions in a profile see it: the profile's tabs here.
    pub fn extension_window(&self, profile: &str) -> Option<Retained<WindowObject>> {
        let ui = self.ui();
        if ui.gone.get() || !ui.hosts.borrow().contains_key(profile) {
            return None;
        }
        let window = ui
            .ext_windows
            .borrow_mut()
            .entry(profile.to_owned())
            .or_insert_with(|| {
                let this = ExtWindow::alloc(self.mtm()).set_ivars(WindowState { profile: profile.to_owned(), owner: self.retain() });
                unsafe { msg_send![super(this), init] }
            })
            .clone();
        Some(ProtocolObject::from_retained(window))
    }
    fn host_profile(&self, controller: &WKWebExtensionController) -> Option<String> {
        self.ui()
            .hosts
            .borrow()
            .iter()
            .find_map(|(profile, host)| std::ptr::eq(&*host.controller, controller).then(|| profile.clone()))
    }
    /// One controller per persistent profile, then the saved extensions.
    pub fn start_extensions(&self) {
        let m = self.mtm();
        for profile in store::profile_ids(&self.ui().db).iter().map(String::as_str) {
            let Some(identifier) = NSUUID::initWithUUIDString(NSUUID::alloc(), &ns(profile)) else {
                continue;
            };
            let controller = unsafe {
                let settings = WKWebExtensionControllerConfiguration::configurationWithIdentifier(&identifier, m);
                // Extension pages present the same Safari identity as ordinary pages.
                // Password managers pick their code path from it.
                let pages = WKWebViewConfiguration::new(m);
                pages.setApplicationNameForUserAgent(Some(&ns(&agent())));
                // Stand-ins for WebExtension namespaces WebKit lacks. See shim.js.
                let shim = WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
                    WKUserScript::alloc(m),
                    &ns(&format!(
                        "{}{}",
                        match (lab("FIS_DEBUG").is_some(), lab("FIS_NO_WRAP").is_some()) {
                            (true, true) => "globalThis.__fisDebug=true;globalThis.__fisNoWrap=true;",
                            (true, false) => "globalThis.__fisDebug=true;",
                            _ => "",
                        },
                        include_str!("shim.js")
                    )),
                    WKUserScriptInjectionTime::AtDocumentStart,
                    false,
                );
                // FIS_NO_SHIM=1 leaves extension pages untouched, to tell host bugs from shim bugs.
                if lab("FIS_NO_SHIM").is_none() {
                    pages.userContentController().addUserScript(&shim);
                }
                settings.setWebViewConfiguration(Some(&pages));
                settings.setDefaultWebsiteDataStore(Some(&profile_store(m, profile)));
                let controller = WKWebExtensionController::initWithConfiguration(WKWebExtensionController::alloc(m), &settings);
                controller.setDelegate(Some(ProtocolObject::from_ref(self)));
                controller
            };
            CONTROLLERS.with_borrow_mut(|all| all.insert(profile.to_owned(), controller.clone()));
            self.ui().hosts.borrow_mut().insert(profile.to_owned(), Host { controller, contexts: Vec::new() });
        }
        for path in store::extensions(&self.ui().db).unwrap_or_default() {
            self.load_extension(PathBuf::from(path), false);
        }
        self.show_extensions();
    }
    /// Copy an unpacked extension folder or archive into fis's library, then load it.
    pub fn install_extension(&self, source: &Path) {
        let name = source
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "extension".into());
        let folder = library();
        let target = (1..)
            .map(|n| if n == 1 { folder.join(&name) } else { folder.join(format!("{n}-{name}")) })
            .find(|p| !p.exists())
            .unwrap_or_else(|| folder.join(&name));
        if let Err(e) = std::fs::create_dir_all(&folder).and_then(|_| copy_tree(source, &target)) {
            return self.tell("The extension could not be copied", &e.to_string());
        }
        self.load_extension(target, true);
    }
    fn load_extension(&self, path: PathBuf, ask: bool) {
        let this = self.retain();
        let url = NSURL::fileURLWithPath(&ns(&path.to_string_lossy()));
        let ready = RcBlock::new(move |extension: *mut WKWebExtension, error: *mut NSError| {
            match unsafe { Retained::retain(extension) } {
                Some(extension) => this.adopt_extension(path.clone(), extension, ask),
                None => {
                    let reason = unsafe { error.as_ref() }
                        .map(|e| e.localizedDescription().to_string())
                        .unwrap_or_else(|| "The folder has no readable manifest.".into());
                    if ask {
                        let _ = std::fs::remove_dir_all(&path).or_else(|_| std::fs::remove_file(&path));
                        this.tell("This is not an extension fis can load", &reason);
                    } else {
                        eprintln!("Extension {} failed to load: {reason}", path.display());
                    }
                }
            }
        });
        unsafe { WKWebExtension::extensionWithResourceBaseURL_completionHandler(&url, &ready, self.mtm()) };
    }
    fn adopt_extension(&self, path: PathBuf, extension: Retained<WKWebExtension>, ask: bool) {
        let ui = self.ui();
        let name = unsafe { extension.displayName() }
            .map(|n| n.to_string())
            .unwrap_or_else(|| "Unnamed extension".into());
        if ask {
            let permissions = strings(&*unsafe { extension.requestedPermissions() }, |p| p.to_string());
            let sites = strings(&*unsafe { extension.allRequestedMatchPatterns() }, |p| unsafe { p.string() }.to_string());
            let everywhere = sites.iter().any(|p| p == "<all_urls>" || p.starts_with("*://*/") || p.starts_with("http://*/") || p.starts_with("https://*/"));
            let detail = format!(
                "{}It is added to the Personal and Work profiles with separate storage, and never to private tabs. Everything it asks for is listed below.{}",
                if everywhere { "It can read and change every website you visit, including what you type. " } else { "" },
                if wants_companion(&extension) {
                    "\n\nIt expects a companion desktop app. fis answers those requests itself (timers and the clipboard) and passes nothing to other apps."
                } else {
                    ""
                }
            );
            let mut list = String::from("Permissions\n");
            for p in &permissions {
                list.push_str(&format!("  {p}\n"));
            }
            list.push_str("\nSites it can read and change\n");
            for p in &sites {
                list.push_str(&format!("  {p}\n"));
            }
            if sites.is_empty() {
                list.push_str("  none\n");
            }
            if !self.agree_list(&format!("Add \u{201c}{name}\u{201d} to fis?"), &detail, &list, "Add Extension") {
                let _ = std::fs::remove_dir_all(&path).or_else(|_| std::fs::remove_file(&path));
                return;
            }
        }
        // A stable identifier keeps the extension's own storage across launches.
        let identifier = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| name.clone());
        let origin = extension_origin(&identifier, ask);
        let controllers: Vec<(String, Retained<WKWebExtensionController>)> = ui
            .hosts
            .borrow()
            .iter()
            .map(|(profile, host)| (profile.clone(), host.controller.clone()))
            .collect();
        let mut loaded: Vec<(String, Retained<WKWebExtensionController>, Retained<WKWebExtensionContext>)> = Vec::new();
        let mut failure = None;
        for (profile, controller) in controllers {
            let context = unsafe {
                let context = WKWebExtensionContext::contextForExtension(&extension);
                context.setUniqueIdentifier(&ns(&identifier));
                // A fixed origin keeps the extension's IndexedDB and its open pages across launches.
                if let Some(base) = NSURL::URLWithString(&ns(&origin)) {
                    context.setBaseURL(&base);
                }
                for permission in extension.requestedPermissions().allObjects().iter() {
                    context.setPermissionStatus_forPermission(
                        WKWebExtensionContextPermissionStatus::GrantedExplicitly,
                        &permission,
                    );
                }
                for pattern in extension.allRequestedMatchPatterns().allObjects().iter() {
                    context.setPermissionStatus_forMatchPattern(
                        WKWebExtensionContextPermissionStatus::GrantedExplicitly,
                        &pattern,
                    );
                }
                // Safari-class extensions message a companion app without asking.
                // fis answers those messages itself, so the permission is safe to grant.
                if wants_companion(&extension) {
                    context.setPermissionStatus_forPermission(
                        WKWebExtensionContextPermissionStatus::GrantedExplicitly,
                        &ns(NATIVE),
                    );
                }
                context
            };
            match unsafe { controller.loadExtensionContext_error(&context) } {
                Ok(()) => loaded.push((profile, controller, context)),
                Err(e) => failure = Some(e.localizedDescription().to_string()),
            }
        }
        if let Some(reason) = failure {
            for (_, controller, context) in &loaded {
                let _ = unsafe { controller.unloadExtensionContext_error(context) };
            }
            if ask {
                let _ = std::fs::remove_dir_all(&path).or_else(|_| std::fs::remove_file(&path));
            }
            return self.tell(&format!("\u{201c}{name}\u{201d} could not be loaded"), &reason);
        }
        for (profile, _, context) in &loaded {
            if let Some(host) = ui.hosts.borrow_mut().get_mut(profile) {
                host.contexts.push(context.clone());
            }
        }
        for (_, _, context) in &loaded {
            let quiet = RcBlock::new(|error: *mut NSError| {
                if let Some(e) = unsafe { error.as_ref() } {
                    eprintln!("Extension background: {}", e.localizedDescription());
                }
            });
            unsafe { context.loadBackgroundContentWithCompletionHandler(&quiet) };
        }
        if let Err(e) = store::add_extension(&ui.db, &path.to_string_lossy()) {
            eprintln!("Extension record: {e}");
        }
        ui.extensions.borrow_mut().push(Installed { path, name });
        self.show_extensions();
        // Extensions load after the window opens. If the restored tab is one of this
        // extension's own pages, it could not load until now.
        let active = ui.active.get();
        let waiting = ui
            .db
            .query_row("SELECT url FROM all_tabs WHERE id=?", [active], |r| r.get::<_, String>(0))
            .is_ok_and(|url| url.starts_with("webkit-extension://"))
            && self.active_view().is_none_or(|v| unsafe { v.URL() }.is_none());
        if waiting {
            let stale = ui.views.borrow_mut().remove(&active);
            if let Some(v) = stale {
                self.retire(&v);
            }
            self.show(active);
        }
    }
    pub fn remove_extension(&self, index: usize) {
        let ui = self.ui();
        if index >= ui.extensions.borrow().len() {
            return;
        }
        let name = ui.extensions.borrow()[index].name.clone();
        if !self.agree(
            &format!("Remove \u{201c}{name}\u{201d}?"),
            "Its files are deleted from fis. Data it saved stays until the profile's website data is cleared.",
            "Remove",
        ) {
            return;
        }
        let unloading: Vec<_> = ui
            .hosts
            .borrow_mut()
            .values_mut()
            .filter(|host| index < host.contexts.len())
            .map(|host| (host.controller.clone(), host.contexts.remove(index)))
            .collect();
        for (controller, context) in unloading {
            let _ = unsafe { controller.unloadExtensionContext_error(&context) };
        }
        let gone = ui.extensions.borrow_mut().remove(index);
        let _ = store::remove_extension(&ui.db, &gone.path.to_string_lossy());
        if gone.path.starts_with(library()) {
            let _ = std::fs::remove_dir_all(&gone.path).or_else(|_| std::fs::remove_file(&gone.path));
            if let Some(name) = gone.path.file_name() {
                let _ = std::fs::remove_file(library().join(format!(".{}.origin", name.to_string_lossy())));
            }
        }
        self.show_extensions();
    }
    /// The toolbar button was pressed: run the extension's action for the current tab.
    pub fn run_extension(&self, index: usize) {
        let ui = self.ui();
        let Some(profile) = self.active_profile() else { return };
        let context = ui.hosts.borrow().get(&profile).and_then(|h| h.contexts.get(index).cloned());
        let Some(context) = context else {
            return self.tell("Extensions are off in private tabs", "Switch to a Personal or Work tab to use this extension.");
        };
        let tab: Retained<TabObject> = ProtocolObject::from_retained(self.extension_tab(ui.active.get(), &profile));
        unsafe {
            trace(|| {
                let action = context.actionForTab(Some(&tab));
                format!(
                    "action for {}: loaded={} popup={:?} enabled={:?} errors={:?}",
                    self.extension_name(&context),
                    context.isLoaded(),
                    action.as_ref().map(|a| a.presentsPopup()),
                    action.as_ref().map(|a| a.isEnabled()),
                    context.errors().iter().map(|e| e.localizedDescription().to_string()).collect::<Vec<_>>()
                )
            });
            context.userGesturePerformedInTab(&tab);
            context.performActionForTab(Some(&tab));
            if let Some(action) = context.actionForTab(Some(&tab)) {
                probe_popup(&action);
            }
        }
    }
    /// Rebuild the toolbar buttons and the Extensions menu.
    pub fn show_extensions(&self) {
        let ui = self.ui();
        let m = self.mtm();
        ui.extension_menu.removeAllItems();
        unsafe {
            ui.extension_menu.addItemWithTitle_action_keyEquivalent(&ns("Add Extension\u{2026}"), Some(sel!(addExtension:)), &ns(""))
        };
        let installed = ui.extensions.borrow();
        if !installed.is_empty() {
            ui.extension_menu.addItem(&NSMenuItem::separatorItem(m));
        }
        for (index, item) in installed.iter().enumerate() {
            let remove = unsafe {
                ui.extension_menu.addItemWithTitle_action_keyEquivalent(
                    &ns(&format!("Remove {}", item.name)),
                    Some(sel!(removeExtension:)),
                    &ns(""),
                )
            };
            remove.setTag(index as isize);
        }
        drop(installed);
        with_app(|w| {
            if !w.ui().addons.isHidden() {
                w.fill_addons();
            }
        });
    }
    pub fn tell(&self, title: &str, detail: &str) {
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(&ns(title));
        alert.setInformativeText(&ns(detail));
        alert.runModal();
    }
    pub fn agree(&self, title: &str, detail: &str, accept: &str) -> bool {
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(&ns(title));
        alert.setInformativeText(&ns(detail));
        alert.addButtonWithTitle(&ns(accept));
        alert.addButtonWithTitle(&ns("Cancel"));
        alert.runModal() == NSAlertFirstButtonReturn
    }
    /// Like `agree`, with a scrolling list under the text so nothing asked for is cut off.
    pub fn agree_list(&self, title: &str, detail: &str, list: &str, accept: &str) -> bool {
        let m = self.mtm();
        let alert = NSAlert::new(m);
        alert.setMessageText(&ns(title));
        alert.setInformativeText(&ns(detail));
        let scroll = NSTextView::scrollableTextView(m);
        scroll.setFrame(rect(0., 0., 380., 170.));
        if let Some(page) = scroll.documentView().and_then(|d| d.downcast::<NSTextView>().ok()) {
            page.setString(&ns(list.trim_end()));
            page.setEditable(false);
            page.setFont(Some(&NSFont::monospacedSystemFontOfSize_weight(11., ui::REGULAR)));
        }
        alert.setAccessoryView(Some(&scroll));
        alert.addButtonWithTitle(&ns(accept));
        alert.addButtonWithTitle(&ns("Cancel"));
        alert.runModal() == NSAlertFirstButtonReturn
    }
    fn extension_name(&self, context: &WKWebExtensionContext) -> String {
        unsafe { context.webExtension().displayName() }
            .map(|n| n.to_string())
            .unwrap_or_else(|| "An extension".into())
    }
    /// The configuration an extension's own page must be created with, if the address is one.
    pub fn extension_page(&self, profile: &str, url: &str) -> Option<Retained<WKWebViewConfiguration>> {
        if address(url).is_some() {
            return None;
        }
        let target = NSURL::URLWithString(&ns(url))?;
        let hosts = self.ui().hosts.borrow();
        let context = unsafe { hosts.get(profile)?.controller.extensionContextForURL(&target) }?;
        unsafe { context.webViewConfiguration() }
    }
    fn with_host(&self, id: i64, act: impl Fn(&WKWebExtensionController, &TabObject)) {
        let ui = self.ui();
        let known = ui.extension_tabs.borrow().get(&id).cloned();
        let profile = match &known {
            Some(tab) => tab.ivars().profile.clone(),
            None => match ui.db.query_row("SELECT profile FROM all_tabs WHERE id=?", [id], |r| r.get::<_, String>(0)) {
                Ok(profile) => profile,
                Err(_) => return,
            },
        };
        let controller = ui.hosts.borrow().get(&profile).map(|h| h.controller.clone());
        if let Some(controller) = controller {
            let tab: Retained<TabObject> = ProtocolObject::from_retained(self.extension_tab(id, &profile));
            act(&controller, &tab);
        }
    }
    pub fn extension_opened(&self, id: i64) {
        self.with_host(id, |c, tab| unsafe { c.didOpenTab(tab) });
    }
    pub fn extension_activated(&self, id: i64) {
        self.with_host(id, |c, tab| unsafe { c.didActivateTab_previousActiveTab(tab, None) });
    }
    pub fn extension_changed(&self, id: i64) {
        self.with_host(id, |c, tab| unsafe {
            c.didChangeTabProperties_forTab(
                WKWebExtensionTabChangedProperties::URL
                    | WKWebExtensionTabChangedProperties::Title
                    | WKWebExtensionTabChangedProperties::Loading,
                tab,
            )
        });
    }
    pub fn extension_closed(&self, id: i64) {
        self.with_host(id, |c, tab| unsafe { c.didCloseTab_windowIsClosing(tab, false) });
        self.ui().extension_tabs.borrow_mut().remove(&id);
    }
    fn each_host(&self, act: impl Fn(&WKWebExtensionController, &str)) {
        let hosts: Vec<(String, Retained<WKWebExtensionController>)> =
            self.ui().hosts.borrow().iter().map(|(p, h)| (p.clone(), h.controller.clone())).collect();
        for (profile, controller) in hosts {
            act(&controller, &profile);
        }
    }
    /// A new window opened after extensions started.
    pub fn extension_window_opened(&self) {
        self.each_host(|c, profile| {
            if let Some(window) = self.extension_window(profile) {
                unsafe { c.didOpenWindow(&window) };
            }
        });
    }
    /// This window is in front. Extension requests come here while it is.
    pub fn extension_window_focused(&self) {
        self.each_host(|c, profile| unsafe {
            c.setDelegate(Some(ProtocolObject::from_ref(self)));
            c.didFocusWindow(self.extension_window(profile).as_deref());
        });
    }
    /// The window is closing with these tabs in it.
    pub fn extension_tabs_closing(&self, ids: &[i64]) {
        for id in ids {
            self.with_host(*id, |c, tab| unsafe { c.didCloseTab_windowIsClosing(tab, true) });
            self.ui().extension_tabs.borrow_mut().remove(id);
        }
    }
    pub fn extension_window_closed(&self) {
        let gone: Vec<(String, Retained<ExtWindow>)> = self.ui().ext_windows.borrow_mut().drain().collect();
        for (profile, window) in gone {
            let controller = self.ui().hosts.borrow().get(&profile).map(|h| h.controller.clone());
            if let Some(c) = controller {
                let window: Retained<WindowObject> = ProtocolObject::from_retained(window);
                unsafe { c.didCloseWindow(&window) };
            }
        }
    }
    /// A tab arrived in this window from `from`, where it was at `index` in its profile.
    pub fn extension_moved(&self, id: i64, from: &Controller, index: usize) {
        let profile = self.ui().db.query_row("SELECT profile FROM all_tabs WHERE id=?", [id], |r| r.get::<_, String>(0));
        let Ok(profile) = profile else { return };
        let old: Option<Retained<WindowObject>> = from.ui().ext_windows.borrow().get(&profile).cloned().map(ProtocolObject::from_retained);
        self.with_host(id, |c, tab| unsafe { c.didMoveTab_fromIndex_inWindow(tab, index, old.as_deref()) });
    }
    // Delegate work, called from the protocol methods on Controller.
    /// Every open window, the one in front first.
    pub fn ext_windows(&self, controller: &WKWebExtensionController) -> Retained<NSArray<WindowObject>> {
        let Some(profile) = self.host_profile(controller) else { return NSArray::new() };
        let first = front().map(|f| f.ui().number);
        let mut open = windows();
        open.sort_by_key(|w| Some(w.ui().number) != first);
        let all: Vec<_> = open.iter().filter_map(|w| w.extension_window(&profile)).collect();
        NSArray::from_retained_slice(&all)
    }
    pub fn ext_focused(&self, controller: &WKWebExtensionController) -> Option<Retained<WindowObject>> {
        let profile = self.host_profile(controller)?;
        front()?.extension_window(&profile)
    }
    pub fn ext_open_tab(&self, controller: &WKWebExtensionController, url: Option<Retained<NSURL>>, activate: bool) -> Option<Retained<TabObject>> {
        let ui = self.ui();
        let profile = self.host_profile(controller)?;
        trace(|| format!("open tab {:?}", url.as_ref().and_then(|u| u.absoluteString()).map(|s| s.to_string())));
        let text = url
            .and_then(|u| u.absoluteString())
            .map(|s| s.to_string())
            .unwrap_or_else(|| store::BLANK.into());
        let id = store::add_in(&ui.db, ui.number, &profile, &text).ok()?;
        self.refresh();
        self.extension_opened(id);
        if activate {
            self.show(id);
        }
        Some(ProtocolObject::from_retained(self.extension_tab(id, &profile)))
    }
    pub fn ext_allow(&self, context: &WKWebExtensionContext, what: &str, items: &[String]) -> bool {
        self.agree_list(
            &format!("\u{201c}{}\u{201d} asks for more access", self.extension_name(context)),
            &format!("{what}:"),
            &items.join("\n"),
            "Allow",
        )
    }
    pub fn ext_popup(&self, action: &WKWebExtensionAction, context: &WKWebExtensionContext) -> bool {
        let ui = self.ui();
        trace(|| "present popup".into());
        let Some(popover) = (unsafe { action.popupPopover() }) else {
            return false;
        };
        let index = ui
            .hosts
            .borrow()
            .values()
            .find_map(|h| h.contexts.iter().position(|c| std::ptr::eq(&**c, context)));
        let _ = index;
        let anchor = ui.addons_button.clone();
        if ui.sidebar_hidden.replace(false) {
            self.layout();
        }
        popover.showRelativeToRect_ofView_preferredEdge(anchor.bounds(), &anchor, NSRectEdge::MaxX);
        probe_popup(action);
        true
    }
    /// Compatibility aid behind FIS_DEBUG_OPEN=<n>:<path>. Loads one of the nth extension's
    /// own pages off screen with error capture, and prints what it logged after ten seconds.
    pub fn debug_open(&self, index: usize, path: &str) {
        const CAPTURE: &str = "window.__e=[];addEventListener('error',e=>__e.push('E:'+e.message+'@'+(e.filename||'').split('/').pop()+':'+e.lineno));addEventListener('unhandledrejection',e=>__e.push('R:'+String(e.reason&&e.reason.message||e.reason).slice(0,300)+' | '+String(e.reason&&e.reason.stack||'').replace(/webkit-extension:\\/\\/[^/]+\\//g,'').slice(0,300)));['error','warn','info'].forEach(k=>{const o=console[k];console[k]=(...a)=>{__e.push(k+':'+a.map(x=>{try{return typeof x==='string'?x:JSON.stringify(x)}catch(_){return String(x)}}).join(' ').slice(0,300));o.apply(console,a)}})";
        let context = self.ui().hosts.borrow().get(store::PERSONAL).and_then(|h| h.contexts.get(index).cloned());
        let Some(context) = context else {
            return eprintln!("debug: no extension {index}");
        };
        let page = unsafe {
            let Some(config) = context.webViewConfiguration() else { return };
            let script = WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
                WKUserScript::alloc(self.mtm()),
                &ns(CAPTURE),
                WKUserScriptInjectionTime::AtDocumentStart,
                false,
            );
            config.userContentController().addUserScript(&script);
            let page = WKWebView::initWithFrame_configuration(WKWebView::alloc(self.mtm()), rect(0., 0., 420., 600.), &config);
            let base = context.baseURL().absoluteString().map(|s| s.to_string()).unwrap_or_default();
            if let Some(url) = NSURL::URLWithString(&ns(&format!("{base}{path}"))) {
                page.loadRequest(&NSURLRequest::requestWithURL(&url));
            }
            page
        };
        let report = RcBlock::new(|value: *mut AnyObject, error: *mut NSError| {
            let text = unsafe { value.as_ref() }
                .and_then(|v| v.downcast_ref::<NSString>())
                .map(|s| s.to_string())
                .unwrap_or_default();
            eprintln!("debug page:\n{text}\n{:?}", unsafe { error.as_ref() }.map(|e| e.localizedDescription().to_string()));
        });
        // FIS_DEBUG_EVAL holds an expression to run in that page after six seconds.
        if let Some(code) = lab("FIS_DEBUG_EVAL") {
            let target = page.clone();
            let run = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| unsafe {
                let wrapped = format!(
                    "Promise.resolve().then(()=>({code})).then(r=>__e.push('EVAL:'+JSON.stringify(r)),e=>__e.push('EVALERR:'+(e&&e.message||e)));0"
                );
                target.evaluateJavaScript_completionHandler(&ns(&wrapped), None);
            });
            unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(6.0, false, &run) };
        }
        let read = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| unsafe {
            page.evaluateJavaScript_completionHandler(
                &ns("location.href+'\\nshim: '+JSON.stringify(window.__fisShim)+'\\nAPIs missing: '+['privacy','management','declarativeNetRequest','webRequest','scripting','contextMenus','menus','downloads','idle','alarms','notifications','commands','windows','browserAction','action','permissions','i18n','webNavigation','cookies'].filter(k=>!(globalThis.browser&&browser[k])).join(',')+'\\n'+(window.__e||[]).slice(0,70).join('\\n')+'\\nTEXT: '+document.body.innerText.slice(0,500)"),
                Some(&report),
            );
        });
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(10.0, false, &read) };
    }
    /// Answer a message an extension sent to its companion desktop app. fis has no bridge
    /// to other apps. It stands in for the few requests Bitwarden's Safari code path needs:
    /// a timer, the clipboard and reopening its popup. Everything else is refused.
    pub fn ext_companion(&self, app: Option<&NSString>, message: &AnyObject, context: &WKWebExtensionContext, reply: &Reply) {
        let refuse = || {
            let refusal = unsafe { NSError::errorWithDomain_code_userInfo(&ns("FisExtensionHost"), 1, None) };
            reply.call((std::ptr::null_mut(), Retained::as_ptr(&refusal) as *mut NSError));
        };
        // Log lines the shim forwards while FIS_DEBUG is set.
        if app.is_some_and(|a| a.to_string() == "fis.debug") {
            if lab("FIS_DEBUG").is_some()
                && let Some(entry) = message.downcast_ref::<NSDictionary>()
            {
                let part = |name: &str| -> String {
                    let value: Option<Retained<AnyObject>> = unsafe { msg_send![entry, objectForKey: &*ns(name)] };
                    value.and_then(|v| v.downcast_ref::<NSString>().map(|s| s.to_string())).unwrap_or_default()
                };
                eprintln!("page {} | {}", part("page"), part("text").replace('\n', " "));
            }
            return reply.call((std::ptr::null_mut(), std::ptr::null_mut()));
        }
        trace(|| {
            let text: Retained<NSString> = unsafe { msg_send![message, description] };
            let text = text.to_string().replace('\n', " ");
            format!("message to {:?}: {}", app.map(|a| a.to_string()), &text[..text.len().min(300)])
        });
        // Only an extension that calls itself Bitwarden and asked for the companion app when
        // it was added may use these stand-ins.
        let known = app.is_some_and(|a| a.to_string() == BITWARDEN)
            && self.extension_name(context).starts_with("Bitwarden")
            && wants_companion(&*unsafe { context.webExtension() });
        let Some(request) = message.downcast_ref::<NSDictionary>().filter(|_| known) else {
            return refuse();
        };
        let field = |name: &str| -> Option<Retained<AnyObject>> { unsafe { msg_send![request, objectForKey: &*ns(name)] } };
        let command = field("command")
            .and_then(|c| c.downcast_ref::<NSString>().map(|s| s.to_string()))
            .unwrap_or_default();
        let data = field("data");
        // Replies echo the request with responseData filled in.
        let answer: Retained<AnyObject> = unsafe { msg_send![request, mutableCopy] };
        let fill = |value: &AnyObject| unsafe {
            let _: () = msg_send![&*answer, setObject: value, forKey: &*ns("responseData")];
        };
        trace(|| format!("companion {command}"));
        match command.as_str() {
            "sleep" => {
                let wait = data
                    .as_ref()
                    .and_then(|d| d.downcast_ref::<NSNumber>())
                    .map(|n| n.doubleValue())
                    .filter(|ms| *ms > 0.)
                    // Sent without a duration, it is the vault-timeout heartbeat.
                    .unwrap_or(10_000.)
                    .clamp(50., 3_600_000.);
                let later = reply.copy();
                let wake = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| {
                    later.call((Retained::as_ptr(&answer) as *mut AnyObject, std::ptr::null_mut()));
                });
                unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(wait / 1000., false, &wake) };
                return;
            }
            "copyToClipboard" => {
                if let Some(text) = data.as_ref().and_then(|d| d.downcast_ref::<NSString>()) {
                    let board = NSPasteboard::generalPasteboard();
                    board.clearContents();
                    board.setString_forType(text, unsafe { NSPasteboardTypeString });
                }
            }
            "readFromClipboard" => {
                // Reading the clipboard is allowed only while the extension's own popup is
                // open in front of the user, never from its background page on its own.
                let open = unsafe { context.actionForTab(None) }
                    .and_then(|a| unsafe { a.popupPopover() })
                    .is_some_and(|p| p.isShown());
                if !open {
                    return refuse();
                }
                if let Some(text) = NSPasteboard::generalPasteboard().stringForType(unsafe { NSPasteboardTypeString }) {
                    fill(&text);
                }
            }
            "showPopover" => {
                if let Some(action) = unsafe { context.actionForTab(None) } {
                    self.ext_popup(&action, context);
                }
            }
            _ => return refuse(),
        }
        reply.call((Retained::as_ptr(&answer) as *mut AnyObject, std::ptr::null_mut()));
    }
    pub fn strings_of<T: objc2::Message>(set: &NSSet<T>, text: impl Fn(&T) -> String) -> Vec<String> {
        strings(set, text)
    }
}
#[test]
fn names_and_origins() {
    let a = random_hex().expect("random bytes");
    assert_eq!(a.len(), 32);
    assert_ne!(Some(a), random_hex(), "each install gets its own origin");
    assert_eq!(short_name("1Password \u{2013} Password Manager"), "1Password");
    assert_eq!(short_name("Bitwarden Password Manager"), "Bitwarden");
    assert_eq!(short_name("fis Test Vault"), "fis Test Vault");
    assert_eq!(stable_origin("bitwarden"), stable_origin("bitwarden"));
    assert_ne!(stable_origin("bitwarden"), stable_origin("vault"));
    assert!(stable_origin("vault").starts_with("webkit-extension://fis-"));
}
