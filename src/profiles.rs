//! Making, renaming and deleting profiles. Each profile keeps its own cookies, logins,
//! site storage and extension storage in a WebKit data store named by the profile's id.
use super::*;

impl Controller {
    /// File > New Profile, or the group menu.
    pub fn new_profile(&self) {
        let Some(name) = self.ask_text(
            "New profile",
            "A profile keeps its own cookies, logins and site data, apart from your other profiles. Extensions are added to it the next time fis starts.",
            "",
        ) else {
            return;
        };
        let name = name.to_string().trim().chars().take(40).collect::<String>();
        if name.is_empty() {
            return;
        }
        let ui = self.ui();
        if store::profiles(&ui.db).unwrap_or_default().iter().any(|(_, n)| n.eq_ignore_ascii_case(&name)) {
            return self.tell("A profile with that name already exists", "Choose another name.");
        }
        let id = NSUUID::UUID().UUIDString().to_string();
        if let Err(e) = store::add_profile(&ui.db, &id, &name) {
            return self.tell("The profile could not be made", &e.to_string());
        }
        for c in windows() {
            c.refresh();
            c.settings_refresh();
        }
        self.create(&id);
    }
    pub fn rename_profile(&self, profile: &str) {
        if profile == store::PRIVATE {
            return;
        }
        let ui = self.ui();
        let Some(name) = self.ask_text("Rename profile", "", &profile_name(profile)) else { return };
        let name = name.to_string().trim().chars().take(40).collect::<String>();
        if name.is_empty() {
            return;
        }
        if let Err(e) = store::rename_profile(&ui.db, profile, &name) {
            return self.tell("The profile could not be renamed", &e.to_string());
        }
        for c in windows() {
            c.refresh();
            c.settings_refresh();
        }
    }
    /// Close every tab of a profile, forget it and erase its website data.
    pub fn delete_profile(&self, profile: &str) {
        let ui = self.ui();
        let all = store::profile_ids(&ui.db);
        if profile == store::PRIVATE || !all.iter().any(|p| p == profile) {
            return;
        }
        if all.len() < 2 {
            return self.tell("This is your only profile", "Make another profile before deleting this one.");
        }
        let name = profile_name(profile);
        if !self.agree(
            &format!("Delete the profile \u{201c}{name}\u{201d}?"),
            "Its tabs close, and its cookies, logins, site data and extension data are erased from this Mac. This cannot be undone.",
            "Delete Profile",
        ) {
            return;
        }
        // Every page using the data store has to be gone before the store can be removed.
        for c in windows() {
            let mine: Vec<i64> = store::tabs(&c.ui().db)
                .unwrap_or_default()
                .into_iter()
                .filter(|t| t.profile == profile && t.window == c.ui().number)
                .map(|t| t.id)
                .collect();
            for id in mine {
                c.close(id);
            }
            if let Some(host) = c.ui().hosts.borrow_mut().remove(profile) {
                for context in &host.contexts {
                    let _ = unsafe { host.controller.unloadExtensionContext_error(context) };
                }
            }
            c.ui().closed.borrow_mut().retain(|(p, _)| p != profile);
            c.ui().collapsed.borrow_mut().remove(profile);
        }
        if let Err(e) = store::delete_profile(&ui.db, profile) {
            return self.tell("The profile could not be deleted", &e.to_string());
        }
        PROFILES.with_borrow_mut(|stores| stores.remove(profile));
        for c in windows() {
            c.refresh();
            c.settings_refresh();
        }
        // WebKit releases closed pages a moment later, so the store is removed after a pause.
        let Some(identifier) = NSUUID::initWithUUIDString(NSUUID::alloc(), &ns(profile)) else { return };
        let m = self.mtm();
        let erase = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| {
            let done = RcBlock::new(|error: *mut NSError| {
                if let Some(e) = unsafe { error.as_ref() } {
                    eprintln!("Profile data removal: {}", e.localizedDescription());
                }
            });
            unsafe { WKWebsiteDataStore::removeDataStoreForIdentifier_completionHandler(&identifier, &done, m) };
        });
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(1.5, false, &erase) };
    }
    /// The right-click menu of a profile's heading in the sidebar.
    pub fn group_menu(&self, index: isize) -> Retained<NSMenu> {
        let m = self.mtm();
        let ui = self.ui();
        let profile = ui.groups.borrow().get(index as usize).cloned().unwrap_or_default();
        let persistent = profile != store::PRIVATE && !profile.is_empty();
        let menu = NSMenu::new(m);
        menu.setAutoenablesItems(false);
        let target: &AnyObject = self;
        let add = |title: &str, action: objc2::runtime::Sel, enabled: bool| {
            let item = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(m), &ns(title), Some(action), &ns("")) };
            unsafe { item.setTarget(Some(target)) };
            item.setTag(index);
            item.setEnabled(enabled);
            menu.addItem(&item);
        };
        add(&format!("New Tab in {}", profile_name(&profile)), sel!(groupAdd:), true);
        menu.addItem(&NSMenuItem::separatorItem(m));
        add("Rename Profile\u{2026}", sel!(renameProfile:), persistent);
        add("Delete Profile\u{2026}", sel!(deleteProfile:), persistent && store::profile_ids(&ui.db).len() > 1);
        menu.addItem(&NSMenuItem::separatorItem(m));
        add("New Profile\u{2026}", sel!(newProfile:), true);
        menu
    }
}
