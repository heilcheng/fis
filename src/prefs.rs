//! Settings, shown inside the browser window over the page rather than in a window of
//! their own, with a list of sections on the left as in other browsers.
use super::*;

/// Sections, in the order they are listed, with their symbols.
const SECTIONS: [(&str, &str); 12] = [
    ("General", "gearshape"),
    ("Appearance", "paintbrush"),
    ("Search", "magnifyingglass"),
    ("Tabs", "square.on.square"),
    ("Privacy", "hand.raised"),
    ("Site settings", "lock.shield"),
    ("Downloads", "arrow.down.circle"),
    ("Passwords and autofill", "key"),
    ("Extensions", "puzzlepiece.extension"),
    ("Developer", "hammer"),
    ("Agents", "sparkles"),
    ("About fis", "info.circle"),
];
/// What a row in Site settings removes.
#[derive(Clone)]
enum Kept {
    Permission(String, String),
    Exception(String),
    Zoom(String),
}
thread_local! {
    /// The Settings page in each window that shows one, by window number.
    static PAGE: RefCell<HashMap<i64, Retained<NSView>>> = RefCell::new(HashMap::new());
    static SECTION: Cell<usize> = const { Cell::new(0) };
    static KEPT: RefCell<Vec<Kept>> = const { RefCell::new(Vec::new()) };
    /// What Settings covered up, to show again when it closes.
    static COVERED: RefCell<HashMap<i64, Vec<Retained<NSView>>>> = RefCell::new(HashMap::new());
}
const WIDE: f64 = 560.;

impl Controller {
    /// Show Settings over the page, or put it away if it is showing.
    pub fn open_settings(&self) {
        if self.settings_open() {
            return self.close_settings();
        }
        self.build_settings();
    }
    pub fn close_settings(&self) {
        let number = self.ui().number;
        if let Some(page) = PAGE.with_borrow_mut(|p| p.remove(&number)) {
            page.removeFromSuperview();
        }
        for v in COVERED.with_borrow_mut(|c| c.remove(&number)).unwrap_or_default() {
            v.setHidden(false);
        }
    }
    /// Draw Settings again, if it is open, so it shows values that changed elsewhere.
    fn settings_open(&self) -> bool {
        PAGE.with_borrow(|p| p.contains_key(&self.ui().number))
    }
    pub fn settings_refresh(&self) {
        if self.settings_open() {
            self.close_settings();
            self.build_settings();
        }
    }
    /// Open Settings at one section, for screenshots in lab builds.
    pub fn show_settings_at(&self, section: usize) {
        SECTION.set(section.min(SECTIONS.len() - 1));
        self.close_settings();
        self.build_settings();
    }
    pub fn settings_section(&self, sender: &AnyObject) {
        SECTION.set((tag_of(sender).max(0) as usize).min(SECTIONS.len() - 1));
        self.settings_refresh();
    }
    fn build_settings(&self) {
        let ui = self.ui();
        let m = self.mtm();
        let target: &AnyObject = self;
        let bounds = ui.card.bounds();
        let page = ui::flip(m, bounds);
        page.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        ui::paint(&page, &ui::rgb(0x101820, 1.0), 16.);
        // The page underneath is hidden while Settings is up, so nothing shows through.
        let mut covered = Vec::new();
        for v in ui.card.subviews().iter() {
            if !v.isHidden() {
                v.setHidden(true);
                covered.push(v.retain());
            }
        }
        COVERED.with_borrow_mut(|c| c.insert(ui.number, covered));

        // Sections, in a column of glass.
        let column = ui::flip(m, rect(12., 12., 212., bounds.size.height - 24.));
        column.setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);
        ui::glass(m, &column, 18., &ui::rgb(ui::WHITE, 0.06));
        let title = ui::label(m, "Settings", 17., ui::SEMIBOLD, &ui::rgb(ui::FROST, 0.95));
        title.setFrame(rect(16., 16., 180., 22.));
        column.addSubview(&title);
        let chosen = SECTION.get();
        for (index, (name, symbol)) in SECTIONS.iter().enumerate() {
            let row = ui::Row::new(m, rect(8., 52. + index as f64 * 32., 196., 30.), index as isize, 10., 0., target, sel!(settingsSection:));
            row.set_selected(index == chosen);
            let mark = ui::icon(m, symbol, 12., &ui::rgb(if index == chosen { ui::BLUE } else { ui::MIST }, 1.0));
            mark.setFrame(rect(9., 7., 18., 16.));
            row.addSubview(&mark);
            let text = ui::label(m, name, 12.5, ui::REGULAR, &ui::rgb(ui::FROST, 0.95));
            text.setFrame(rect(34., 7., 156., 16.));
            row.addSubview(&text);
            column.addSubview(&row);
        }
        page.addSubview(&column);

        let close = ui::icon_button(m, "xmark", 11., "Close Settings", target, sel!(openSettings:));
        close.setFrame(rect(bounds.size.width - 44., 14., 28., 28.));
        close.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        page.addSubview(&close);

        // The chosen section, in a scrolling column.
        let doc = ui::flip(m, rect(0., 0., WIDE + 40., 100.));
        let y = Cell::new(20.);
        self.fill_section(&doc, &y, chosen);
        doc.setFrame(rect(0., 0., WIDE + 40., y.get() + 24.));
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(m), rect(240., 12., bounds.size.width - 252., bounds.size.height - 24.));
        scroll.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        scroll.setDocumentView(Some(&doc));
        page.addSubview(&scroll);

        ui.card.addSubview(&page);
        PAGE.with_borrow_mut(|p| p.insert(ui.number, page));
    }
    fn fill_section(&self, doc: &NSView, y: &Cell<f64>, section: usize) {
        let ui = self.ui();
        let m = self.mtm();
        let target: &AnyObject = self;
        let now = settings::get();
        let place = |v: &NSView, height: f64, gap: f64| {
            v.setFrame(rect(20., y.get(), WIDE, height));
            doc.addSubview(v);
            y.set(y.get() + height + gap);
        };
        let title = |text: &str| {
            let l = ui::label(m, text, 22., ui::SEMIBOLD, &ui::rgb(ui::FROST, 0.95));
            place(&l, 28., 14.);
        };
        let heading = |text: &str| {
            y.set(y.get() + 8.);
            let l = ui::label(m, text, 11., ui::SEMIBOLD, &ui::rgb(ui::FROST, 0.45));
            place(&l, 14., 8.);
        };
        let note = |text: &str| {
            let l = NSTextField::wrappingLabelWithString(&ns(text), m);
            l.setFont(Some(&NSFont::systemFontOfSize_weight(11.5, ui::REGULAR)));
            l.setTextColor(Some(&ui::rgb(ui::FROST, 0.5)));
            l.setPreferredMaxLayoutWidth(WIDE);
            let height = l.fittingSize().height.max(15.);
            place(&l, height, 10.);
        };
        let choice = |text: &str, tag: isize, options: &[&str], selected: usize| {
            let row = ui::flip(m, rect(0., 0., WIDE, 28.));
            let l = ui::label(m, text, 13., ui::REGULAR, &ui::rgb(ui::FROST, 0.92));
            l.setFrame(rect(0., 5., 240., 18.));
            row.addSubview(&l);
            let menu = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(m), rect(WIDE - 290., 1., 290., 26.), false);
            for option in options {
                menu.addItemWithTitle(&ns(option));
            }
            menu.selectItemAtIndex(selected as isize);
            menu.setTag(tag);
            unsafe {
                menu.setTarget(Some(target));
                menu.setAction(Some(sel!(settingChanged:)));
            }
            row.addSubview(&menu);
            place(&row, 28., 10.);
        };
        let toggle = |text: &str, tag: isize, on: bool| {
            let b = unsafe { NSButton::checkboxWithTitle_target_action(&ns(text), Some(target), Some(sel!(settingChanged:)), m) };
            b.setState(if on { NSControlStateValueOn } else { NSControlStateValueOff });
            b.setTag(tag);
            place(&b, 20., 10.);
        };
        let buttons = |items: &[(&str, objc2::runtime::Sel)]| {
            let row = ui::flip(m, rect(0., 0., WIDE, 30.));
            let mut x = 0.;
            for (text, what) in items {
                let b = unsafe { NSButton::buttonWithTitle_target_action(&ns(text), Some(target), Some(*what), m) };
                b.sizeToFit();
                let width = b.frame().size.width + 12.;
                b.setFrame(rect(x, 0., width, 30.));
                row.addSubview(&b);
                x += width + 8.;
            }
            place(&row, 30., 12.);
        };
        // A line in a list with a remove button at its end.
        let listed = |main: &str, side: &str, index: usize| {
            let row = ui::Row::new(m, rect(0., 0., WIDE, 30.), index as isize, 10., 0.04, target, sel!(noop:));
            let l = ui::label(m, main, 12.5, ui::REGULAR, &ui::rgb(ui::FROST, 0.95));
            l.setFrame(rect(12., 7., 300., 16.));
            row.addSubview(&l);
            let s = ui::label(m, side, 11.5, ui::REGULAR, &ui::rgb(ui::FROST, 0.5));
            s.setAlignment(NSTextAlignment::Right);
            s.setFrame(rect(WIDE - 196., 8., 150., 14.));
            row.addSubview(&s);
            let x = ui::icon_button(m, "xmark", 8.5, "Remove", target, sel!(siteForget:));
            x.setTag(index as isize);
            x.setFrame(rect(WIDE - 34., 5., 20., 20.));
            row.addSubview(&x);
            place(&row, 30., 4.);
        };

        title(SECTIONS[section].0);
        match section {
            0 => {
                choice("When fis opens", 19, &settings::STARTUP, now.startup);
                heading("Default browser");
                let mine = self.is_default_browser();
                note(if mine {
                    "fis is your default browser. Links from other apps open here in a new tab."
                } else {
                    "Another browser opens links from other apps. macOS asks you to confirm the change."
                });
                if !mine {
                    buttons(&[("Make fis the Default Browser", sel!(makeDefault:))]);
                }
                heading("Reading mode notes");
                match self.vault_name() {
                    Some(name) => {
                        note(&format!("Highlights and notes are saved as Markdown in \u{201c}{name}/fis\u{201d}, one note per page, updated as you highlight. Private tabs are never saved."));
                        buttons(&[("Change Folder\u{2026}", sel!(obsidianChoose:)), ("Stop Saving", sel!(obsidianForget:))]);
                    }
                    None => {
                        note("Keep your highlights and notes in Obsidian, or any folder, as one Markdown note per page.");
                        buttons(&[("Save to Obsidian\u{2026}", sel!(obsidianChoose:))]);
                    }
                }
                heading("Shortcuts");
                note("Command-K command palette. Command-T new tab, Shift-Command-N private tab, Command-L address. Option-Command-P pin a tab. Shift-Command-B bookmark. Command-Y history. Shift-Command-R reading mode. Command-comma Settings.");
            }
            1 => {
                choice("Appearance", 18, &settings::LOOKS, now.look);
                note("Applies the next time fis opens. Panels use the system\u{2019}s Liquid Glass.");
                let zooms: Vec<&str> = settings::ZOOMS.iter().map(|z| z.0).collect();
                choice("Page zoom", 20, &zooms, now.zoom);
                note("For sites you have not zoomed yourself. Command-plus and Command-minus set a zoom for one site.");
                let fonts: Vec<&str> = settings::FONTS.iter().map(|f| f.0).collect();
                choice("Smallest text size", 21, &fonts, now.font);
                choice("New tab scene", 14, &settings::SCENES, now.scene);
                toggle("Animate the new tab scene", 2, now.animate);
                note("Sites always show their own logo. Each is fetched once, without cookies, and cached.");
            }
            2 => {
                let engines: Vec<&str> = settings::ENGINES.iter().map(|e| e.0).collect();
                choice("Search engine", 1, &engines, now.search);
                toggle("Suggest history and bookmarks while typing an address", 22, now.suggest);
                note("Suggestions come from this Mac only. Nothing you type is sent anywhere until you press Return.");
            }
            3 => {
                choice("Hidden tabs", 12, &settings::BACKGROUND, now.background);
                let sleeps: Vec<&str> = settings::SLEEP.iter().map(|e| e.0).collect();
                choice("Sleep background tabs", 6, &sleeps, now.sleep);
                let awake: Vec<&str> = settings::AWAKE.iter().map(|e| e.0).collect();
                choice("Background tabs kept awake", 25, &awake, now.awake);
                toggle("Let videos start playing on their own", 26, now.autoplay);
                note("Older background tabs sleep to save memory and wake where you left them: scroll position, history and what you typed. Tabs that are pinned, playing or on a call stay awake.");
                note("A sleeping tab frees its memory and keeps its login, scroll position and form text. Tabs playing media, using the camera or microphone, or pinned, stay awake.");
                heading("Arranging tabs");
                note("Drag a tab up or down within its folder. Pin a tab with Option-Command-P to keep it at the top. Command-click a link to open it in a background tab. Right-click a tab to show it beside the one in front.");
                heading("Profiles");
                note("Each profile keeps its own cookies, logins and site data. Right-click a profile in the sidebar for the same choices.");
                let tabs = store::tabs(&ui.db).unwrap_or_default();
                let all = store::profiles(&ui.db).unwrap_or_default();
                for (index, (id, name)) in all.iter().enumerate() {
                    let count = tabs.iter().filter(|t| &t.profile == id).count();
                    let row = ui::Row::new(m, rect(0., 0., WIDE, 30.), index as isize, 10., 0.04, target, sel!(noop:));
                    let l = ui::label(m, name, 12.5, ui::REGULAR, &ui::rgb(ui::FROST, 0.95));
                    l.setFrame(rect(12., 7., 300., 16.));
                    row.addSubview(&l);
                    let side = ui::label(m, &format!("{count} tab{}", if count == 1 { "" } else { "s" }), 11.5, ui::REGULAR, &ui::rgb(ui::FROST, 0.5));
                    side.setAlignment(NSTextAlignment::Right);
                    side.setFrame(rect(WIDE - 220., 8., 140., 14.));
                    row.addSubview(&side);
                    let rename = ui::icon_button(m, "pencil", 10., &format!("Rename {name}"), target, sel!(profileRename:));
                    rename.setTag(index as isize);
                    rename.setFrame(rect(WIDE - 62., 5., 22., 20.));
                    row.addSubview(&rename);
                    let delete = ui::icon_button(m, "trash", 10., &format!("Delete {name}"), target, sel!(profileDelete:));
                    delete.setTag(index as isize);
                    delete.setEnabled(all.len() > 1);
                    delete.setFrame(rect(WIDE - 34., 5., 22., 20.));
                    row.addSubview(&delete);
                    place(&row, 30., 4.);
                }
                buttons(&[("New Profile\u{2026}", sel!(newProfile:))]);
            }
            4 => {
                choice("Privacy mode", 15, &settings::MODES, now.mode);
                note("Relaxed breaks the fewest sites. Balanced blocks ads, trackers and fingerprinting scripts. Private adds social trackers, a UTC time zone and a standard screen size.");
                toggle("Block trackers and ads", 3, now.block);
                toggle("Remove click-tracking parameters from links", 4, now.strip);
                toggle("Upgrade known sites to HTTPS", 5, now.https);
                toggle("Tell sites not to sell or share my data (Global Privacy Control)", 16, now.gpc);
                toggle("Harden private tabs with Lockdown Mode", 13, now.lockdown);
                note("Lockdown Mode turns off web fonts, WebGL and similar features in private tabs.");
                choice("When fis quits", 17, &settings::ON_QUIT, now.quit);
                buttons(&[
                    ("Clear History\u{2026}", sel!(clearHistory:)),
                    ("Clear Website Data\u{2026}", sel!(clearData:)),
                    ("Blocklists\u{2026}", sel!(settingsPrivacy:)),
                ]);
            }
            5 => {
                let mut kept = Vec::new();
                heading("Permissions you answered");
                let permissions = store::all_permissions(&ui.db).unwrap_or_default();
                if permissions.is_empty() {
                    note("None yet. When a site asks for the camera, microphone or motion sensors and you tick \u{201c}Remember for this site\u{201d}, it is listed here.");
                }
                for (host, kind, allow) in permissions {
                    listed(&host, &format!("{kind} \u{00b7} {}", if allow { "Allowed" } else { "Denied" }), kept.len());
                    kept.push(Kept::Permission(host, kind));
                }
                heading("Blocking turned off");
                let exempt = store::exceptions(&ui.db).unwrap_or_default();
                if exempt.is_empty() {
                    note("Blocking is on for every site.");
                }
                for host in exempt {
                    listed(&host, "Blocking off", kept.len());
                    kept.push(Kept::Exception(host));
                }
                heading("Zoom");
                let zooms = store::all_zooms(&ui.db).unwrap_or_default();
                if zooms.is_empty() {
                    note("No site has a zoom of its own.");
                }
                for (host, factor) in zooms {
                    listed(&host, &format!("{:.0}%", factor * 100.), kept.len());
                    kept.push(Kept::Zoom(host));
                }
                KEPT.with_borrow_mut(|k| *k = kept);
            }
            6 => {
                toggle("Ask where to save each download", 23, now.ask_save);
                note("Otherwise files go straight to your Downloads folder, with a number added when a name is taken.");
                buttons(&[("Open Downloads Folder", sel!(openDownloadsFolder:))]);
            }
            7 => {
                note("fis does not keep passwords itself. Use a password manager extension such as Bitwarden or 1Password, or the macOS Passwords app.");
                buttons(&[("Open the Passwords App", sel!(openPasswords:))]);
                heading("Cards and contact details");
                note("Saved in your macOS Keychain and filled only when you choose an entry, on HTTPS pages, after you confirm. Hidden fields are never filled.");
                buttons(&[("Manage Autofill\u{2026}", sel!(settingsAddons:))]);
            }
            8 => {
                let installed = ui.extensions.borrow();
                if installed.is_empty() {
                    note("No extensions yet.");
                }
                for item in installed.iter() {
                    let l = ui::label(m, &item.name, 13., ui::REGULAR, &ui::rgb(ui::FROST, 0.92));
                    place(&l, 18., 8.);
                }
                drop(installed);
                note("Extensions run in your Personal and Work tabs, never in private tabs. Each one is asked for at install and can be removed in Add-ons.");
                buttons(&[("Add Extension\u{2026}", sel!(addExtension:)), ("Manage in Add-ons\u{2026}", sel!(settingsAddons:))]);
            }
            9 => {
                toggle("Enable Web Inspector (right-click, Inspect Element)", 7, now.inspector);
                toggle("Run JavaScript on pages", 8, now.javascript);
                let agents: Vec<&str> = settings::AGENTS.iter().map(|e| e.0).collect();
                choice("Identify as", 9, &agents, now.agent);
                note("Other identities are for broken sites. They make this browser easier to tell apart.");
                note("Develop menu: View Page Source, Reload Ignoring Cache, Copy Page Address.");
            }
            10 => {
                toggle("Let AI agents use fis", 24, now.agents);
                note("Claude Code, Codex, Antigravity and local agents can open pages, read them, click and type, the way you would. They only ever see the tabs of the Agent profile, which keeps its own cookies and logins: sign in there to mail or anything else you want an agent to use. Personal, Work and private tabs stay out of reach, and every step shows in the sidebar.");
                note("fis listens on this Mac only (127.0.0.1), and an agent needs your token, which the buttons below copy. Scripts of the agent's own run only on local development servers such as http://localhost:3000.");
                if now.agents {
                    heading("Give agents tasks");
                    note("File, Ask an Agent (Shift-Command-A): say what you want done, such as comparing a product's price across shops. A runner hands it to your agent, which works in the Agent tabs and reports back here. Start the runner once in Terminal with one of these.");
                    buttons(&[("Copy Runner for Claude Code", sel!(agentRunClaude:)), ("Copy Runner for Codex", sel!(agentRunCodex:)), ("Copy Runner for Another Agent", sel!(agentRunOther:))]);
                    heading("Connect an agent");
                    note("Each button copies a setup with your token. Paste it in Terminal, or into the agent's MCP settings.");
                    buttons(&[("Copy for Claude Code", sel!(agentCopyClaude:)), ("Copy for Codex", sel!(agentCopyCodex:)), ("Copy MCP JSON", sel!(agentCopyJson:))]);
                    buttons(&[("New Token", sel!(agentNewToken:))]);
                    note("After a new token, agents set up with the old one can no longer connect.");
                }
            }
            _ => {
                let version = NSBundle::mainBundle()
                    .objectForInfoDictionaryKey(&ns("CFBundleShortVersionString"))
                    .and_then(|v| v.downcast::<NSString>().ok())
                    .map(|v| v.to_string())
                    .unwrap_or_default();
                let l = ui::label(m, &format!("fis {version}"), 15., ui::MEDIUM, &ui::rgb(ui::FROST, 0.95));
                place(&l, 20., 8.);
                note("A small, private browser for macOS. Pages are drawn by Apple\u{2019}s WebKit, the engine Safari uses, so security fixes arrive with macOS updates.");
                note(&lists::credits());
            }
        }
        if section != 5 {
            KEPT.with_borrow_mut(Vec::clear);
        }
        y.set(y.get() + 6.);
        let foot = ui::label(m, "Changes apply to pages opened or reloaded from now on.", 11.5, ui::REGULAR, &ui::rgb(ui::FROST, 0.4));
        place(&foot, 16., 0.);
    }
    /// Remove one remembered site setting, from its row in Site settings.
    pub fn site_forget(&self, sender: &AnyObject) {
        let index = tag_of(sender).max(0) as usize;
        let Some(item) = KEPT.with_borrow(|k| k.get(index).cloned()) else { return };
        let ui = self.ui();
        let done = match &item {
            Kept::Permission(host, kind) => store::forget_permission(&ui.db, host, kind),
            Kept::Zoom(host) => store::forget_zoom(&ui.db, host),
            Kept::Exception(host) => {
                ui.exempt.borrow_mut().remove(host);
                store::set_exception(&ui.db, host, false)
            }
        };
        if let Err(e) = done {
            eprintln!("Site setting: {e}");
        }
        let exception = matches!(item, Kept::Exception(_));
        with_app(|w| {
            if exception {
                w.lists_changed();
            }
            w.settings_refresh();
        });
    }
    fn is_default_browser(&self) -> bool {
        let workspace = NSWorkspace::sharedWorkspace();
        let Some(probe) = NSURL::URLWithString(&ns("https://example.com/")) else { return false };
        let mine = NSBundle::mainBundle().bundleURL();
        workspace
            .URLForApplicationToOpenURL(&probe)
            .and_then(|u| u.path())
            .zip(mine.path())
            .is_some_and(|(theirs, ours)| theirs.to_string() == ours.to_string())
    }
    pub fn make_default(&self) {
        let workspace = NSWorkspace::sharedWorkspace();
        let mine = NSBundle::mainBundle().bundleURL();
        // macOS shows its own confirmation. Settings is drawn again once it answers.
        for scheme in ["http", "https"] {
            let done = RcBlock::new(move |_: *mut NSError| {
                dispatch2::DispatchQueue::main().exec_async(|| with_app(|c| c.settings_refresh()));
            });
            unsafe { workspace.setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(&mine, &ns(scheme), Some(&done)) };
        }
    }
    pub fn open_downloads_folder(&self) {
        let folder = NSURL::fileURLWithPath(&ns(&format!("{}/Downloads", NSHomeDirectory())));
        NSWorkspace::sharedWorkspace().openURL(&folder);
    }
    pub fn open_passwords(&self) {
        let workspace = NSWorkspace::sharedWorkspace();
        if let Some(app) = workspace.URLForApplicationWithBundleIdentifier(&ns("com.apple.Passwords")) {
            workspace.openURL(&app);
        }
    }
}
