//! The Privacy panel beside the Add-ons button: the privacy mode, what is being blocked,
//! and the data controls, one click away.
use super::*;

const WIDTH: f64 = 336.;
const ABOUT: [&str; 3] = [
    "Relaxed: no blocking or link cleaning. For sites that break.",
    "Balanced: ad, tracker, fingerprinter and Meta blocking, link cleaning. Private tabs are hardened.",
    "Private: Balanced plus social trackers, more fingerprinting lists, UTC time and a standard screen.",
];
fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
impl Controller {
    pub fn toggle_privacy(&self) {
        let ui = self.ui();
        ui.addons.setHidden(true);
        ui.downloads_panel.setHidden(true);
        if ui.privacy.isHidden() {
            self.fill_privacy();
            ui.privacy.setHidden(false);
        } else {
            ui.privacy.setHidden(true);
        }
    }
    pub fn fill_privacy(&self) {
        let ui = self.ui();
        let m = self.mtm();
        let target: &AnyObject = self;
        let now = settings::get();
        ui::empty(&ui.privacy);
        let y = Cell::new(14.);
        let heading = |text: &str| {
            let l = ui::label(m, text, 11., ui::SEMIBOLD, &ui::rgb(ui::FROST, 0.42));
            l.setFrame(rect(18., y.get() + 4., WIDTH - 36., 14.));
            ui.privacy.addSubview(&l);
            y.set(y.get() + 26.);
        };
        let entry = |symbol: &str, tint: u32, title: &str, detail: &str, tag: isize, what: Option<objc2::runtime::Sel>| {
            let row = ui::Row::new(m, rect(8., y.get(), WIDTH - 16., 30.), tag, 11., 0., target, what.unwrap_or(sel!(noop:)));
            let mark = ui::icon(m, symbol, 12., &ui::rgb(tint, 1.0));
            mark.setFrame(rect(9., 7., 18., 16.));
            row.addSubview(&mark);
            let text = ui::label(m, title, 12.5, ui::REGULAR, &ui::rgb(ui::FROST, 0.95));
            text.setFrame(rect(34., 7., 170., 16.));
            row.addSubview(&text);
            let side = ui::label(m, detail, 11., ui::REGULAR, &ui::rgb(ui::FROST, 0.45));
            side.setAlignment(NSTextAlignment::Right);
            side.setFrame(rect(WIDTH - 16. - 132., 8., 122., 14.));
            row.addSubview(&side);
            ui.privacy.addSubview(&row);
            y.set(y.get() + 32.);
        };
        let note = |text: &str, lines: f64| {
            let l = NSTextField::wrappingLabelWithString(&ns(text), m);
            l.setFont(Some(&NSFont::systemFontOfSize_weight(11., ui::REGULAR)));
            l.setTextColor(Some(&ui::rgb(ui::FROST, 0.5)));
            l.setFrame(rect(16., y.get(), WIDTH - 32., 15. * lines));
            ui.privacy.addSubview(&l);
            y.set(y.get() + 15. * lines + 8.);
        };

        heading("Privacy mode");
        let modes = ui::segments(m, rect(14., y.get(), WIDTH - 28., 36.), &settings::MODES, now.mode, target, sel!(privacyMode:));
        ui.privacy.addSubview(&modes);
        y.set(y.get() + 44.);
        note(ABOUT[now.mode.min(2)], 2.);

        heading("Blocking");
        if now.block {
            // Blocking for the site in front, which can be switched off when a page breaks.
            let host = self.active_host();
            if !host.is_empty() {
                let exempt = ui.exempt.borrow().contains(&host);
                entry(
                    if exempt { "xmark.shield" } else { "checkmark.shield.fill" },
                    if exempt { ui::AMBER } else { ui::BLUE },
                    &format!("On {host}"),
                    if exempt { "Off for this site" } else { "On" },
                    0,
                    Some(sel!(siteToggle:)),
                );
            }
            // One line for all the lists. The full list opens on a click.
            let every = lists::status();
            let on = every.iter().filter(|(_, state)| !state.off).count() + 1;
            let trouble = every.iter().any(|(_, state)| !state.off && state.note.starts_with("Failed"));
            let open = ui.lists_open.get();
            entry(
                if open { "chevron.down" } else { "chevron.right" },
                if trouble { ui::AMBER } else { ui::MIST },
                &format!("Blocklists \u{00b7} {on} on"),
                &format!("{} rules", grouped(lists::total())),
                0,
                Some(sel!(listsOpen:)),
            );
            if open {
                for (index, (source, state)) in every.into_iter().enumerate() {
                    let (symbol, tint, detail) = if state.off {
                        ("circle", ui::MIST, "Off".to_owned())
                    } else if !state.note.is_empty() && state.list.is_none() {
                        (if state.note.starts_with("Failed") { "exclamationmark.triangle" } else { "arrow.down.circle" }, ui::AMBER, state.note.split('.').next().unwrap_or("").to_owned())
                    } else if state.list.is_some() {
                        ("checkmark.circle.fill", ui::BLUE, format!("{} rules", grouped(state.rules)))
                    } else {
                        ("circle.dashed", ui::MIST, "Waiting".to_owned())
                    };
                    entry(symbol, tint, source.name, &detail, index as isize, Some(sel!(listToggle:)));
                }
                entry("checkmark.shield", ui::MIST, "fis starter list", &format!("{} hosts", privacy::TRACKERS.len()), 0, None);
                entry("plus", ui::MIST, "Add a list by address\u{2026}", "", 0, Some(sel!(listAdd:)));
                if lists::status().iter().any(|(source, _)| lists::is_custom(source)) {
                    entry("minus", ui::MIST, "Remove an added list\u{2026}", "", 0, Some(sel!(listRemove:)));
                }
                entry("arrow.clockwise", ui::MIST, "Update lists now", "", 0, Some(sel!(listsUpdate:)));
                note("Click a list to turn it on or off. Lists come from their publishers over HTTPS, weekly.", 2.);
            }
        } else {
            note("Blocking is off in this mode. Choose Balanced or Private, or turn it on in Settings.", 2.);
        }

        heading("Data");
        entry("clock.arrow.circlepath", ui::MIST, "Clear history\u{2026}", "", 0, Some(sel!(clearHistory:)));
        entry("trash", ui::MIST, "Clear website data\u{2026}", "", 0, Some(sel!(clearData:)));
        let here = self.active_host();
        if !here.is_empty() && store::has_permissions(&ui.db, &self.active_permission_key()) {
            entry("hand.raised", ui::MIST, &format!("Forget permissions for {here}"), "", 0, Some(sel!(permissionsReset:)));
        }
        entry("gearshape", ui::MIST, "All privacy settings\u{2026}", "", 0, Some(sel!(openSettings:)));
        ui.privacy.setToolTip(Some(&ns(&lists::credits())));
        ui.privacy.setFrame(rect(8., 0., WIDTH, y.get() + 6.));
        self.layout();
    }
    /// Switch privacy mode everywhere: settings, live pages, icons and any open panel.
    pub fn set_mode(&self, mode: usize) {
        let ui = self.ui();
        if let Err(e) = settings::choose_mode(&ui.db, mode) {
            eprintln!("Mode write: {e}");
        }
        // Settings shows the switches the mode just changed, so draw it again.
        with_app(|w| w.settings_refresh());
        // Private mode also turns on the wider social and fingerprinting lists.
        lists::set_optional(&ui.db, mode == 2);
        with_app(|w| {
            w.icons_changed();
            w.lists_changed();
        });
    }
    /// The site in the address field, without a leading www.
    pub fn active_host(&self) -> String {
        let url = self.ui().entry.stringValue().to_string();
        if address(&url).is_none() || url == store::BLANK { String::new() } else { host_of(&url) }
    }
    /// Give one page the blocking rules its site should have. Returns whether it is blocked.
    pub fn arm(&self, id: i64, view: &WKWebView, host: &str) -> bool {
        let ui = self.ui();
        let block = settings::get().block && !ui.exempt.borrow().contains(host);
        unsafe {
            let rules = view.configuration().userContentController();
            rules.removeAllContentRuleLists();
            rules.addContentRuleList(&ui.rule);
            if block {
                SHIELDS.with_borrow(|shields| {
                    if let Some(list) = shields {
                        rules.addContentRuleList(list);
                    }
                });
                lists::attach(&rules);
            }
        }
        ui.armed.borrow_mut().insert(id, block);
        block
    }
    /// Give every live page the current rules. They take effect on its next load.
    pub fn lists_changed(&self) {
        let ui = self.ui();
        let live: Vec<(i64, Retained<WKWebView>)> = ui.views.borrow().iter().map(|(id, v)| (*id, v.clone())).collect();
        for (id, view) in live {
            let host = unsafe { view.URL() }.and_then(|u| u.absoluteString()).map(|u| host_of(&u.to_string())).unwrap_or_default();
            self.arm(id, &view, &host);
        }
        if !ui.privacy.isHidden() {
            self.fill_privacy();
        }
    }
    /// Turn blocking off, or back on, for the site in front, and load it again.
    pub fn toggle_site(&self) {
        let ui = self.ui();
        let host = self.active_host();
        if host.is_empty() {
            return;
        }
        let exempt = !ui.exempt.borrow().contains(&host);
        if exempt {
            ui.exempt.borrow_mut().insert(host.clone());
        } else {
            ui.exempt.borrow_mut().remove(&host);
        }
        if let Err(e) = store::set_exception(&ui.db, &host, exempt) {
            eprintln!("Exception write: {e}");
        }
        self.lists_changed();
        if let Some(view) = self.active_view() {
            unsafe { view.reload() };
        }
    }
    pub fn toggle_list(&self, index: usize) {
        if let Some((source, _)) = lists::status().into_iter().nth(index) {
            lists::toggle(&self.ui().db, source);
        }
    }
    pub fn add_list(&self) {
        let Some(url) = self.ask_text("Add a blocklist", "The https:// address of a list in Adblock Plus or uBlock format. fis downloads it now and again weekly.", "") else {
            return;
        };
        if let Err(problem) = lists::add(&self.ui().db, &url.to_string()) {
            self.tell("The list was not added", problem);
        }
        self.fill_privacy();
    }
    /// Remove the most recently added list, after asking.
    pub fn remove_list(&self) {
        let Some((source, _)) = lists::status().into_iter().filter(|(s, _)| lists::is_custom(s)).last() else { return };
        if self.agree("Remove this added list?", source.url, "Remove") {
            lists::remove(self.mtm(), &self.ui().db, source);
        }
    }
    /// Links handed over by other apps open as new tabs.
    pub fn open_external(&self, url: &str) {
        let ui = self.ui();
        if address(url).is_none() {
            return;
        }
        let Some(clean) = resolve(url).and_then(|u| u.absoluteString()).map(|s| s.to_string()) else { return };
        let profile = self.active_profile().filter(|p| p != store::PRIVATE).unwrap_or_else(|| store::PERSONAL.into());
        if let Ok(id) = store::add_in(&ui.db, ui.number, &profile, &clean) {
            self.refresh();
            self.extension_opened(id);
            self.show(id);
            ui.window.makeKeyAndOrderFront(None);
        }
    }
}
#[test]
fn rule_counts_are_grouped() {
    assert_eq!(grouped(0), "0");
    assert_eq!(grouped(999), "999");
    assert_eq!(grouped(75840), "75,840");
    assert_eq!(grouped(1234567), "1,234,567");
}
