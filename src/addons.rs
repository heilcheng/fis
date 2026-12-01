//! The Add-ons panel: one sidebar button that opens the list of extensions, their
//! settings, and saved cards and contact details for autofill.
use super::*;

const WIDTH: f64 = 336.;

impl Controller {
    pub fn toggle_addons(&self) {
        let ui = self.ui();
        if ui.addons.isHidden() {
            self.fill_addons();
            ui.addons.setHidden(false);
        } else {
            ui.addons.setHidden(true);
        }
    }
    /// Rebuild the panel's rows. It is short, so nothing is cached.
    pub fn fill_addons(&self) {
        let ui = self.ui();
        let m = self.mtm();
        let target: &AnyObject = self;
        ui::empty(&ui.addons);
        let y = Cell::new(12.);
        let heading = |text: &str| {
            let l = ui::label(m, text, 11., ui::SEMIBOLD, &ui::rgb(ui::FROST, 0.42));
            l.setFrame(rect(16., y.get() + 4., WIDTH - 32., 14.));
            ui.addons.addSubview(&l);
            y.set(y.get() + 26.);
        };
        // A row with a symbol, a title, and up to two small buttons shown on hover.
        let entry = |symbol: &str, title: &str, tag: isize, open: objc2::runtime::Sel, extras: &[(&str, &str, objc2::runtime::Sel)]| {
            let row = ui::Row::new(m, rect(8., y.get(), WIDTH - 16., 30.), tag, 11., 0., target, open);
            let mark = ui::icon(m, symbol, 12., &ui::rgb(ui::MIST, 1.0));
            mark.setFrame(rect(9., 7., 18., 16.));
            row.addSubview(&mark);
            let text = ui::label(m, title, 12.5, ui::REGULAR, &ui::rgb(ui::FROST, 0.95));
            text.setFrame(rect(34., 7., WIDTH - 16. - 34. - 26. * extras.len() as f64 - 6., 16.));
            row.addSubview(&text);
            if !extras.is_empty() {
                let tools = ui::flip(m, rect(WIDTH - 16. - 26. * extras.len() as f64 - 4., 3., 26. * extras.len() as f64, 24.));
                for (slot, (glyph, hint, what)) in extras.iter().enumerate() {
                    let b = ui::icon_button(m, glyph, 10., hint, target, *what);
                    b.setTag(tag);
                    b.setFrame(rect(26. * slot as f64, 0., 24., 24.));
                    tools.addSubview(&b);
                }
                row.addSubview(&tools);
                row.set_accessory(&tools);
            }
            ui.addons.addSubview(&row);
            y.set(y.get() + 32.);
        };
        let note = |text: &str| {
            let l = NSTextField::wrappingLabelWithString(&ns(text), m);
            l.setFont(Some(&NSFont::systemFontOfSize_weight(11., ui::REGULAR)));
            l.setTextColor(Some(&ui::rgb(ui::FROST, 0.5)));
            l.setFrame(rect(16., y.get(), WIDTH - 32., 30.));
            ui.addons.addSubview(&l);
            y.set(y.get() + 36.);
        };

        heading("Extensions");
        let names: Vec<String> = ui.extensions.borrow().iter().map(|e| extensions::short_name(&e.name)).collect();
        for (index, name) in names.iter().enumerate() {
            entry(
                "puzzlepiece.extension",
                name,
                index as isize,
                sel!(extensionClicked:),
                &[("gearshape", "Extension settings", sel!(extensionOptions:)), ("xmark", "Remove this extension", sel!(removeExtension:))],
            );
        }
        entry("plus", "Add extension\u{2026}", 0, sel!(addExtension:), &[]);

        y.set(y.get() + 8.);
        heading("Autofill");
        let saved = if ui.autofill_open.get() { autofill::entries() } else { Vec::new() };
        if !ui.autofill_open.get() {
            entry("lock", "Show saved cards and details", 0, sel!(autofillUnlock:), &[]);
        }
        for (index, item) in saved.iter().enumerate() {
            entry(
                if item.is_card() { "creditcard" } else { "person.text.rectangle" },
                &item.summary(),
                index as isize,
                sel!(autofillFill:),
                &[("xmark", "Delete this entry", sel!(autofillRemove:))],
            );
        }
        entry("plus", "Add card\u{2026}", 0, sel!(autofillAddCard:), &[]);
        entry("plus", "Add contact details\u{2026}", 0, sel!(autofillAddContact:), &[]);
        note("Kept in your macOS Keychain. Click an entry to fill the page you are on. Security codes are never saved.");
        ui.addons.setFrame(rect(8., 0., WIDTH, y.get() + 6.));
        self.layout();
    }
    pub fn addon_settings(&self, index: usize) {
        let ui = self.ui();
        let Some(profile) = self.active_profile().filter(|p| p != store::PRIVATE) else {
            return self.tell("Extensions are off in private tabs", "Switch to a Personal or Work tab first.");
        };
        let found = ui
            .hosts
            .borrow()
            .get(&profile)
            .and_then(|h| h.contexts.get(index).map(|c| (h.controller.clone(), unsafe { c.optionsPageURL() })));
        match found {
            Some((controller, Some(url))) => {
                ui.addons.setHidden(true);
                self.ext_open_tab(&controller, Some(url), true);
            }
            Some((_, None)) => self.tell("This extension has no settings page", "Open its popup from the list for its own controls."),
            None => {}
        }
    }
    /// A small form in an alert. Returns the typed values in field order.
    fn ask_form(&self, title: &str, detail: &str, fields: &[(&str, &str)]) -> Option<Vec<String>> {
        let m = self.mtm();
        let alert = NSAlert::new(m);
        alert.setMessageText(&ns(title));
        alert.setInformativeText(&ns(detail));
        alert.addButtonWithTitle(&ns("Save"));
        alert.addButtonWithTitle(&ns("Cancel"));
        let form = ui::flip(m, rect(0., 0., 300., fields.len() as f64 * 30.));
        let inputs: Vec<Retained<NSTextField>> = fields
            .iter()
            .enumerate()
            .map(|(line, (name, hint))| {
                let l = NSTextField::labelWithString(&ns(name), m);
                l.setFrame(rect(0., line as f64 * 30. + 4., 92., 18.));
                form.addSubview(&l);
                let f = NSTextField::initWithFrame(NSTextField::alloc(m), rect(96., line as f64 * 30., 204., 24.));
                f.setPlaceholderString(Some(&ns(hint)));
                form.addSubview(&f);
                f
            })
            .collect();
        for pair in inputs.windows(2) {
            unsafe { pair[0].setNextKeyView(Some(&pair[1])) };
        }
        alert.setAccessoryView(Some(&form));
        if let Some(first) = inputs.first() {
            alert.window().setInitialFirstResponder(Some(first));
        }
        (alert.runModal() == NSAlertFirstButtonReturn).then(|| inputs.iter().map(|f| f.stringValue().to_string()).collect())
    }
    fn keep(&self, entry: autofill::Entry) {
        let mut all = autofill::entries();
        all.push(entry);
        match autofill::save(all) {
            Ok(()) => {
                self.ui().autofill_open.set(true);
                self.fill_addons();
            }
            Err(e) => self.tell("The Keychain did not accept the entry", &e),
        }
    }
    pub fn autofill_add_card(&self) {
        let Some(v) = self.ask_form(
            "Add a card",
            "Saved in your macOS Keychain on this Mac only. The security code is never saved; you type it at checkout.",
            &[("Label", "Personal Visa"), ("Name on card", ""), ("Card number", ""), ("Month", "MM"), ("Year", "YYYY")],
        ) else {
            return;
        };
        match autofill::card(&v[0], &v[1], &v[2], &v[3], &v[4]) {
            Ok(entry) => self.keep(entry),
            Err(problem) => self.tell("The card was not saved", problem),
        }
    }
    pub fn autofill_add_contact(&self) {
        const KEYS: [&str; 9] = ["label", "name", "email", "phone", "street", "city", "region", "postal", "country"];
        let Some(v) = self.ask_form(
            "Add contact details",
            "Saved in your macOS Keychain on this Mac only. Leave any line empty.",
            &[("Label", "Home"), ("Full name", ""), ("Email", ""), ("Phone", ""), ("Street", ""), ("City", ""), ("State", ""), ("Postcode", ""), ("Country", "")],
        ) else {
            return;
        };
        let mut fields: Vec<(String, String)> = KEYS.iter().zip(v).map(|(k, v)| (k.to_string(), v.trim().to_owned())).collect();
        if fields.iter().skip(1).all(|f| f.1.is_empty()) {
            return;
        }
        if fields[0].1.is_empty() {
            fields[0].1 = "Details".into();
        }
        fields.retain(|f| !f.1.is_empty());
        self.keep(autofill::Entry { kind: "contact".into(), fields });
    }
    pub fn autofill_remove(&self, index: usize) {
        let mut all = autofill::entries();
        if index >= all.len() || !self.agree("Delete this saved entry?", &all[index].summary(), "Delete") {
            return;
        }
        all.remove(index);
        if let Err(e) = autofill::save(all) {
            self.tell("The Keychain did not delete the entry", &e);
        }
        self.fill_addons();
    }
    /// Type a saved entry into the visible page. Runs in an isolated script world, so the
    /// page's own scripts cannot read the filler or its data, only the fields once filled.
    pub fn autofill_fill(&self, index: usize) {
        let ui = self.ui();
        let Some(entry) = autofill::entries().get(index).cloned() else { return };
        let Some(v) = self.active_view() else {
            return self.tell("Open the page first", "Autofill types into the page you are looking at.");
        };
        let url = unsafe { v.URL() }.and_then(|u| u.absoluteString()).map(|s| s.to_string()).unwrap_or_default();
        if address(&url).is_none() || url == store::BLANK {
            return self.tell("This page cannot be filled", "Autofill works on HTTPS pages only.");
        }
        let host = host_of(&url);
        // The details go to the site named in the address field, so say which one first.
        let what = if entry.is_card() { "card" } else { "details" };
        if !self.agree(&format!("Fill your {what} on {host}?"), &entry.summary(), "Fill") {
            return;
        }
        // The page kept running while the question was up. If it moved on, stop.
        let after = unsafe { v.URL() }.and_then(|u| u.absoluteString()).map(|s| s.to_string()).unwrap_or_default();
        if host_of(&after) != host {
            return self.tell("The page changed", "Nothing was filled.");
        }
        ui.addons.setHidden(true);
        let this = self.retain();
        let done = RcBlock::new(move |value: *mut AnyObject, error: *mut NSError| {
            let count = unsafe { value.as_ref() }.and_then(|v| v.downcast_ref::<NSNumber>()).map(|n| n.intValue()).unwrap_or(0);
            let text = match (unsafe { error.as_ref() }, count) {
                (Some(_), _) => "Autofill could not run on this page".to_owned(),
                (None, 0) => format!("No matching fields on {host}. Payment forms inside frames cannot be filled yet."),
                (None, n) => format!("Filled {n} fields on {host}"),
            };
            this.ui().notice.setStringValue(&ns(&text));
        });
        unsafe {
            v.evaluateJavaScript_inFrame_inContentWorld_completionHandler(
                &ns(&autofill::script(&entry)),
                None,
                &WKContentWorld::defaultClientWorld(self.mtm()),
                Some(&done),
            );
        }
    }
}
