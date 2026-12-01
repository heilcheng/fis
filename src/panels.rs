//! Settings window, developer tools, favourites and the housekeeping around them.
use super::*;

/// Control tags in the settings window and the setting each one edits.
const FIELDS: [(isize, &str, bool); 23] = [
    (26, "autoplay", false),
    (25, "awake", true),
    (24, "agents", false),
    (19, "startup", true),
    (20, "zoom", true),
    (21, "font", true),
    (22, "suggest", false),
    (23, "ask_save", false),
    (18, "look", true),
    (16, "gpc", false),
    (17, "quit", true),
    (14, "scene", true),
    (12, "background", true),
    (13, "lockdown", false),
    (1, "search", true),
    (2, "animate", false),
    (3, "block", false),
    (4, "strip", false),
    (5, "https", false),
    (6, "sleep", true),
    (7, "inspector", false),
    (8, "javascript", false),
    (9, "agent", true),
];
impl Controller {
    pub fn setting_changed(&self, sender: &AnyObject) {
        let tag = tag_of(sender);
        if tag == 15 {
            let mode: isize = unsafe { msg_send![sender, indexOfSelectedItem] };
            return self.set_mode(mode.max(0) as usize);
        }
        let Some((_, key, list)) = FIELDS.iter().find(|f| f.0 == tag) else { return };
        let value: isize = unsafe {
            if *list { msg_send![sender, indexOfSelectedItem] } else { msg_send![sender, state] }
        };
        if let Err(e) = settings::set(&self.ui().db, key, value as i64) {
            eprintln!("Setting write: {e}");
        }
        match *key {
            "animate" | "scene" => with_app(|w| w.animate()),
            "block" => with_app(|w| w.lists_changed()),
            "agents" => {
                agent::sync(&self.ui().db);
                with_app(|w| w.settings_refresh());
            }
            _ => {}
        }
    }
    pub fn clear_history(&self) {
        if !self.agree(
            "Clear browsing history?",
            "Every address fis remembers is removed, with the zoom levels, permission answers and site icons it kept for them. Open tabs and bookmarks stay.",
            "Clear History",
        ) {
            return;
        }
        let db = &self.ui().db;
        if let Err(e) = db.execute_batch("DELETE FROM history; DELETE FROM zoom; DELETE FROM permissions; PRAGMA wal_checkpoint(TRUNCATE);") {
            eprintln!("Clear history: {e}");
        }
        icons::forget_all();
        self.icons_changed();
    }
    /// Apply the "When fis quits" setting. Website data removal is asynchronous, so the
    /// run loop is kept turning until WebKit reports back, for at most four seconds.
    pub fn before_quit(&self) {
        let ui = self.ui();
        super::QUITTING.set(true);
        if ui.quitting.replace(true) {
            return;
        }
        let choice = settings::get().quit;
        if choice == 0 {
            return;
        }
        if let Err(e) = ui.db.execute("DELETE FROM history", []) {
            eprintln!("Clear history: {e}");
        }
        ui.closed.borrow_mut().clear();
        if choice < 2 {
            return;
        }
        let m = self.mtm();
        let every = store::profile_ids(&self.ui().db);
        let left = Rc::new(Cell::new(every.len()));
        for profile in every.iter().map(String::as_str) {
            let left = left.clone();
            let done = RcBlock::new(move || left.set(left.get() - 1));
            unsafe {
                profile_store(m, profile).removeDataOfTypes_modifiedSince_completionHandler(
                    &WKWebsiteDataStore::allWebsiteDataTypes(m),
                    &NSDate::distantPast(),
                    &done,
                );
            }
        }
        let until = Instant::now() + Duration::from_secs(4);
        while left.get() > 0 && Instant::now() < until {
            pump();
        }
    }
    pub fn clear_data(&self) {
        if !self.agree(
            "Clear website data in every profile?",
            "Cookies, logins, caches and site storage are removed from all your profiles. You will be signed out everywhere. This cannot be undone.",
            "Clear Website Data",
        ) {
            return;
        }
        let m = self.mtm();
        for profile in store::profile_ids(&self.ui().db).iter().map(String::as_str) {
            let done = RcBlock::new(|| {});
            unsafe {
                profile_store(m, profile).removeDataOfTypes_modifiedSince_completionHandler(
                    &WKWebsiteDataStore::allWebsiteDataTypes(m),
                    &NSDate::distantPast(),
                    &done,
                );
            }
        }
    }
    /// Show the page's current markup in a plain text window.
    pub fn view_source(&self) {
        let Some(v) = self.active_view() else { return };
        let this = self.retain();
        let title = self.ui().entry.stringValue().to_string();
        let show = RcBlock::new(move |value: *mut AnyObject, _: *mut NSError| {
            let Some(text) = unsafe { value.as_ref() }.and_then(|v| v.downcast_ref::<NSString>()) else { return };
            let m = this.mtm();
            let frame = rect(0., 0., 860., 640.);
            let window = unsafe {
                NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(m),
                    frame,
                    NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Resizable,
                    NSBackingStoreType::Buffered,
                    false,
                )
            };
            unsafe { window.setReleasedWhenClosed(false) };
            window.setTitle(&ns(&format!("Source of {title}")));
            window.setAppearance(ui::appearance().as_deref());
            let scroll = NSTextView::scrollableTextView(m);
            scroll.setFrame(frame);
            if let Some(page) = scroll.documentView().and_then(|d| d.downcast::<NSTextView>().ok()) {
                page.setString(text);
                page.setEditable(false);
                page.setFont(Some(&NSFont::monospacedSystemFontOfSize_weight(11.5, ui::REGULAR)));
            }
            window.setContentView(Some(&scroll));
            window.center();
            window.makeKeyAndOrderFront(None);
            this.ui().aux.borrow_mut().push(window);
        });
        unsafe { v.evaluateJavaScript_completionHandler(&ns("document.documentElement.outerHTML"), Some(&show)) };
    }
    pub fn print_page(&self) {
        let ui = self.ui();
        let Some(v) = self.active_view() else { return };
        unsafe {
            let job = v.printOperationWithPrintInfo(&NSPrintInfo::sharedPrintInfo());
            if let Some(page) = job.view() {
                page.setFrame(v.bounds());
            }
            job.runOperationModalForWindow_delegate_didRunSelector_contextInfo(&ui.window, None, None, std::ptr::null_mut());
        }
    }
    pub fn copy_address(&self) {
        let text = self.ui().entry.stringValue();
        if !text.is_empty() {
            let board = NSPasteboard::generalPasteboard();
            board.clearContents();
            board.setString_forType(&text, unsafe { NSPasteboardTypeString });
        }
    }
    /// Put background tabs to sleep once they have been idle for the chosen time.
    pub fn sleep_idle(&self) {
        let minutes = settings::SLEEP[settings::get().sleep].1;
        if minutes > 0 {
            self.sleep_older_than(minutes * 60);
        }
    }
    /// Sleep background tabs idle for at least this long, unless they are busy.
    pub fn sleep_older_than(&self, seconds: u64) {
        let ui = self.ui();
        let active = ui.active.get();
        let stale: Vec<i64> = ui
            .last_used
            .borrow()
            .iter()
            .filter(|(id, used)| **id != active && !self.in_split(**id) && used.elapsed().as_secs() >= seconds && !store::is_pinned(&ui.db, **id))
            .map(|(id, _)| *id)
            .collect();
        for id in stale {
            self.sleep_if_quiet(id);
        }
    }
    /// Keep only the most recent background tabs awake. Older ones sleep once they have
    /// been out of sight for 20 seconds, and wake where they were when chosen again.
    pub fn trim_awake(&self) {
        let keep = settings::AWAKE[settings::get().awake].1;
        if keep == 0 {
            return;
        }
        let ui = self.ui();
        let active = ui.active.get();
        let mut background: Vec<(i64, Instant)> = ui
            .last_used
            .borrow()
            .iter()
            .filter(|(id, _)| **id != active && !self.in_split(**id) && ui.views.borrow().contains_key(id) && !store::is_pinned(&ui.db, **id))
            .map(|(id, used)| (*id, *used))
            .collect();
        background.sort_by(|a, b| b.1.cmp(&a.1));
        for (id, used) in background.into_iter().skip(keep) {
            if used.elapsed().as_secs() >= settings::AWAKE_GRACE {
                self.sleep_if_quiet(id);
            }
        }
    }
    /// Sleep one background tab, unless it is on a call or playing something.
    fn sleep_if_quiet(&self, id: i64) {
        let ui = self.ui();
        {
            let Some(v) = ui.views.borrow().get(&id).cloned() else {
                ui.last_used.borrow_mut().remove(&id);
                return;
            };
            // A call in progress is never interrupted.
            let capturing = unsafe {
                v.cameraCaptureState() != WKMediaCaptureState::None || v.microphoneCaptureState() != WKMediaCaptureState::None
            };
            if capturing {
                return;
            }
            // Neither is a tab you can hear. Muted autoplay video, which news and video
            // sites run everywhere, does not count: those are the pages that cost most.
            let this = self.retain();
            let decide = RcBlock::new(move |value: *mut AnyObject, _: *mut NSError| {
                let audible = unsafe { value.as_ref() }.and_then(|v| v.downcast_ref::<NSNumber>()).is_some_and(|n| n.as_bool());
                if !audible && !this.on_screen(id) {
                    this.put_to_sleep(id);
                    this.restyle();
                }
            });
            unsafe {
                v.evaluateJavaScript_inFrame_inContentWorld_completionHandler(
                    &ns("[...document.querySelectorAll('video,audio')].some((m) => !m.paused && !m.muted && m.volume > 0)"),
                    None,
                    &WKContentWorld::defaultClientWorld(self.mtm()),
                    Some(&decide),
                )
            };
        }
    }
    /// Release a page, keeping what WebKit can restore: history, scroll position, form text.
    pub fn put_to_sleep(&self, id: i64) {
        let ui = self.ui();
        if lab("FIS_DEBUG_SLEEP").is_some() {
            eprintln!("sleep tab {id}");
        }
        let view = ui.views.borrow_mut().remove(&id);
        if let Some(v) = view {
            if let Some(state) = unsafe { v.interactionState() } {
                ui.states.borrow_mut().insert(id, state);
            }
            let pool = unsafe { v.configuration().processPool() };
            self.retire(&v);
            // WebKit keeps the processes of closed pages in a cache to reuse them. A
            // sleeping tab is meant to give its memory back, so the cache is emptied.
            let clear = sel!(_clearWebProcessCache);
            if unsafe { msg_send![&*pool, respondsToSelector: clear] } {
                let _: () = unsafe { msg_send![&*pool, _clearWebProcessCache] };
            }
        }
        ui.last_used.borrow_mut().remove(&id);
    }
    pub fn icons_changed(&self) {
        self.show_pins();
        self.refresh();
    }
    /// An icon view for a host, or None when there is no cached icon or icons are off.
    pub fn site_icon(&self, host: &str, side: f64) -> Option<Retained<NSImageView>> {
        let image = icons::get(host)?;
        let view = NSImageView::imageViewWithImage(&image, self.mtm());
        view.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        view.setFrame(rect(0., 0., side, side));
        view.setWantsLayer(true);
        if let Some(l) = view.layer() {
            l.setCornerRadius((side / 5.).round());
            l.setMasksToBounds(true);
        }
        Some(view)
    }
    /// Rebuild the favourites grid and its menu from the database.
    pub fn show_pins(&self) {
        let ui = self.ui();
        let m = self.mtm();
        let target: &AnyObject = self;
        let pins = store::pins(&ui.db).unwrap_or_default();
        for v in ui.pins_box.subviews().iter() {
            v.removeFromSuperview();
        }
        let tile = (SIDEBAR - 24. - 18.) / 4.;
        let wanted = true;
        for (index, (_, name, url)) in pins.iter().enumerate().take(12) {
            let (column, line) = ((index % 4) as f64, (index / 4) as f64);
            let pin = ui::Row::new(m, rect(column * (tile + 6.), line * 42., tile, 36.), index as isize, 9., 0.06, target, sel!(pinClicked:));
            let host = host_of(url);
            if wanted {
                icons::want(&host, icons::guesses(url.split('/').take(3).collect::<Vec<_>>().join("/").as_str()), true);
            }
            match self.site_icon(&host, 20.) {
                Some(icon) => {
                    icon.setFrame(rect(((tile - 20.) / 2.).round(), 8., 20., 20.));
                    pin.addSubview(&icon);
                }
                None => {
                    let mark = ui::plain_mark(m, "globe", 20.);
                    mark.setFrame(rect(((tile - 20.) / 2.).round(), 8., 20., 20.));
                    pin.addSubview(&mark);
                }
            }
            pin.setToolTip(Some(&ns(name)));
            pin.setAccessibilityLabel(Some(&ns(name)));
            ui.pins_box.addSubview(&pin);
        }
        ui.fav_menu.removeAllItems();
        unsafe { ui.fav_menu.addItemWithTitle_action_keyEquivalent(&ns("Add or Remove Current Page"), Some(sel!(addFavourite:)), &ns("d")) };
        if !pins.is_empty() {
            ui.fav_menu.addItem(&NSMenuItem::separatorItem(m));
        }
        let removal = NSMenu::initWithTitle(NSMenu::alloc(m), &ns("Remove"));
        for (index, (_, name, _)) in pins.iter().enumerate().take(12) {
            let key = if index < 9 { (index + 1).to_string() } else { String::new() };
            let open = unsafe { ui.fav_menu.addItemWithTitle_action_keyEquivalent(&ns(name), Some(sel!(pinClicked:)), &ns(&key)) };
            open.setTag(index as isize);
            let remove = unsafe { removal.addItemWithTitle_action_keyEquivalent(&ns(name), Some(sel!(removeFavourite:)), &ns("")) };
            remove.setTag(index as isize);
        }
        if !pins.is_empty() {
            ui.fav_menu.addItem(&NSMenuItem::separatorItem(m));
            let parent = unsafe { ui.fav_menu.addItemWithTitle_action_keyEquivalent(&ns("Remove Favourite"), None, &ns("")) };
            parent.setSubmenu(Some(&removal));
        }
        *ui.pins.borrow_mut() = pins;
        self.layout();
    }
    /// The favourite, if any, that the page in the address field belongs to.
    fn favourite_here(&self) -> Option<usize> {
        let ui = self.ui();
        let url = ui.entry.stringValue().to_string();
        let home = url.split(['?', '#']).next().unwrap_or("").trim_end_matches('/').to_owned();
        if home.is_empty() {
            return None;
        }
        ui.pins.borrow().iter().position(|p| p.2.trim_end_matches('/') == home)
    }
    /// The star in the address field: add this page to favourites, or take it out again.
    pub fn toggle_favourite(&self) {
        match self.favourite_here() {
            Some(index) => self.remove_favourite(index),
            None => self.add_favourite(),
        }
        self.sync_star();
    }
    pub fn sync_star(&self) {
        let ui = self.ui();
        let saved = self.favourite_here().is_some();
        let url = ui.entry.stringValue().to_string();
        let usable = address(&url).is_some() && url != store::BLANK;
        if let Some(image) = ui::symbol(if saved { "star.fill" } else { "star" }, 11.5, ui::MEDIUM) {
            ui.star.setImage(Some(&image));
        }
        ui.star.setContentTintColor(Some(&*if saved { ui::rgb(ui::AMBER, 1.0) } else { ui::rgb(ui::FROST, 0.55) }));
        ui.star.setHidden(!usable);
        let hint = ns(if saved { "Remove from favourites" } else { "Add to favourites" });
        ui.star.setToolTip(Some(&hint));
        ui.star.setAccessibilityLabel(Some(&hint));
    }
    pub fn add_favourite(&self) {
        let ui = self.ui();
        let url = ui.entry.stringValue().to_string();
        if address(&url).is_none() || url == store::BLANK || ui.pins.borrow().len() >= 12 {
            return;
        }
        let home = url.split(['?', '#']).next().unwrap_or(&url).to_owned();
        let title = ui.window.title().to_string();
        let host = host_of(&url);
        let name = if title.is_empty() || title.len() > 28 { host } else { title };
        if let Err(e) = store::add_pin(&ui.db, &name, &home) {
            eprintln!("Favourite: {e}");
        }
        with_app(|w| w.show_pins());
    }
    pub fn remove_favourite(&self, index: usize) {
        let ui = self.ui();
        let position = ui.pins.borrow().get(index).map(|p| p.0);
        if let Some(position) = position {
            let _ = store::remove_pin(&ui.db, position);
            with_app(|w| w.show_pins());
        }
    }
    /// Draw the thin loading bar for the active page.
    pub fn sync_progress(&self) {
        let ui = self.ui();
        let card = ui.card.frame();
        let state = self.active_view().map(|v| unsafe { (v.isLoading(), v.estimatedProgress()) });
        match state {
            Some((true, done)) if done < 1. && !ui.card.isHidden() => {
                ui.progress.setHidden(false);
                ui.progress.setFrame(rect(card.origin.x + 12., card.origin.y + 1., ((card.size.width - 24.) * done.max(0.06)).round(), 2.));
            }
            _ => ui.progress.setHidden(true),
        }
    }
    pub fn ask_text(&self, title: &str, prompt: &str, initial: &str) -> Option<Retained<NSString>> {
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(&ns(title));
        alert.setInformativeText(&ns(prompt));
        alert.addButtonWithTitle(&ns("OK"));
        alert.addButtonWithTitle(&ns("Cancel"));
        let field = NSTextField::initWithFrame(NSTextField::alloc(self.mtm()), rect(0., 0., 280., 24.));
        field.setStringValue(&ns(initial));
        alert.setAccessoryView(Some(&field));
        alert.window().setInitialFirstResponder(Some(&field));
        (alert.runModal() == NSAlertFirstButtonReturn).then(|| field.stringValue())
    }
}
