//! Everyday browser features: the downloads list, moving and duplicating tabs, zoom that is
//! remembered per site, sign-in prompts, and permissions that can be remembered.
use super::*;
use std::path::PathBuf;

const WIDTH: f64 = 336.;

pub struct Download {
    pub task: Retained<WKDownload>,
    pub name: String,
    pub path: PathBuf,
    /// 0 while running, 1 when saved, 2 when it failed.
    pub state: u8,
}
impl Controller {
    pub fn download_started(&self, task: &WKDownload, path: PathBuf) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.ui().notice.setStringValue(&ns(&format!("Downloading {name}")));
        self.ui().downloads.borrow_mut().push(Download { task: task.retain(), name, path, state: 0 });
        self.downloads_changed();
    }
    pub fn download_ended(&self, task: &WKDownload, failure: Option<String>) {
        let ui = self.ui();
        let mut name = String::new();
        if let Some(d) = ui.downloads.borrow_mut().iter_mut().find(|d| std::ptr::eq(&*d.task, task)) {
            d.state = if failure.is_some() { 2 } else { 1 };
            name = d.name.clone();
        }
        ui.notice.setStringValue(&ns(&match failure {
            Some(reason) => format!("Download failed: {reason}"),
            None => format!("Saved to Downloads: {name}"),
        }));
        self.downloads_changed();
    }
    fn downloads_changed(&self) {
        let ui = self.ui();
        let busy = ui.downloads.borrow().iter().any(|d| d.state == 0);
        ui.downloads_button.setContentTintColor(Some(&*if busy { ui::rgb(ui::AMBER, 1.0) } else { ui::rgb(ui::FROST, 0.72) }));
        if !ui.downloads_panel.isHidden() {
            self.fill_downloads();
        }
    }
    pub fn toggle_downloads(&self) {
        let ui = self.ui();
        ui.addons.setHidden(true);
        ui.privacy.setHidden(true);
        if ui.downloads_panel.isHidden() {
            self.fill_downloads();
            ui.downloads_panel.setHidden(false);
        } else {
            ui.downloads_panel.setHidden(true);
        }
    }
    pub fn fill_downloads(&self) {
        let ui = self.ui();
        let m = self.mtm();
        let target: &AnyObject = self;
        ui::empty(&ui.downloads_panel);
        let mut y = 12.;
        let heading = ui::label(m, "Downloads", 11., ui::SEMIBOLD, &ui::rgb(ui::FROST, 0.42));
        heading.setFrame(rect(16., y + 4., WIDTH - 32., 14.));
        ui.downloads_panel.addSubview(&heading);
        y += 26.;
        let list = ui.downloads.borrow();
        for (index, item) in list.iter().enumerate().rev().take(12) {
            let row = ui::Row::new(m, rect(8., y, WIDTH - 16., 30.), index as isize, 11., 0., target, sel!(downloadReveal:));
            let (symbol, tint, detail) = match item.state {
                1 => ("checkmark.circle.fill", ui::MIST, "Show in Finder".to_owned()),
                2 => ("exclamationmark.triangle", ui::AMBER, "Failed".to_owned()),
                _ => ("arrow.down.circle", ui::AMBER, format!("{:.0}%", unsafe { item.task.progress().fractionCompleted() } * 100.)),
            };
            let mark = ui::icon(m, symbol, 12., &ui::rgb(tint, 1.0));
            mark.setFrame(rect(9., 7., 18., 16.));
            row.addSubview(&mark);
            let text = ui::label(m, &item.name, 12.5, ui::REGULAR, &ui::rgb(ui::FROST, 0.95));
            text.setFrame(rect(34., 7., 180., 16.));
            row.addSubview(&text);
            let side = ui::label(m, &detail, 11., ui::REGULAR, &ui::rgb(ui::FROST, 0.45));
            side.setAlignment(NSTextAlignment::Right);
            side.setFrame(rect(WIDTH - 16. - 112., 8., 102., 14.));
            row.addSubview(&side);
            ui.downloads_panel.addSubview(&row);
            y += 32.;
        }
        let note = ui::label(
            m,
            if list.is_empty() { "Nothing downloaded since fis opened." } else { "Files are saved to your Downloads folder." },
            11.,
            ui::REGULAR,
            &ui::rgb(ui::FROST, 0.5),
        );
        note.setFrame(rect(16., y + 2., WIDTH - 32., 14.));
        ui.downloads_panel.addSubview(&note);
        y += 24.;
        if list.iter().any(|d| d.state != 0) {
            let clear = ui::Row::new(m, rect(8., y, WIDTH - 16., 30.), 0, 11., 0., target, sel!(downloadsClear:));
            let mark = ui::icon(m, "xmark.circle", 12., &ui::rgb(ui::MIST, 1.0));
            mark.setFrame(rect(9., 7., 18., 16.));
            clear.addSubview(&mark);
            let text = ui::label(m, "Clear finished from this list", 12.5, ui::REGULAR, &ui::rgb(ui::FROST, 0.95));
            text.setFrame(rect(34., 7., 240., 16.));
            clear.addSubview(&text);
            ui.downloads_panel.addSubview(&clear);
            y += 32.;
        }
        drop(list);
        ui.downloads_panel.setFrame(rect(8., 0., WIDTH, y + 6.));
        self.layout();
    }
    pub fn reveal_download(&self, index: usize) {
        let path = self.ui().downloads.borrow().get(index).filter(|d| d.state == 1).map(|d| d.path.clone());
        if let Some(path) = path {
            let url = NSURL::fileURLWithPath(&ns(&path.to_string_lossy()));
            NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[url]));
        }
    }
    pub fn clear_downloads(&self) {
        self.ui().downloads.borrow_mut().retain(|d| d.state == 0);
        self.downloads_changed();
    }
    /// Move the current tab one place up or down within its profile.
    pub fn move_tab(&self, up: bool) {
        let ui = self.ui();
        if store::move_tab(&ui.db, ui.active.get(), up).unwrap_or(false) {
            self.refresh();
        }
    }
    pub fn duplicate_tab(&self) {
        let ui = self.ui();
        let found: Option<(String, String)> = ui
            .db
            .query_row("SELECT profile,url FROM all_tabs WHERE id=?", [ui.active.get()], |r| Ok((r.get(0)?, r.get(1)?)))
            .ok();
        if let Some((profile, url)) = found
            && let Ok(id) = store::add_in(&ui.db, ui.number, &profile, &url)
        {
            self.refresh();
            self.extension_opened(id);
            self.show(id);
        }
    }
    /// Ask to use the camera, microphone or sensors, unless the user already chose for this site.
    /// `origin` is the page's scheme, host and port; answers are kept per origin and profile.
    pub fn permit(&self, origin: &str, kind: &str, question: &str, detail: &str) -> bool {
        let ui = self.ui();
        // A private tab neither uses nor leaves remembered answers.
        let private = self.active_profile().as_deref() == Some(store::PRIVATE);
        let key = self.permission_key(origin);
        let host = key.as_str();
        if !private && let Some(known) = store::permission(&ui.db, host, kind) {
            return known;
        }
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(&ns(question));
        alert.setInformativeText(&ns(detail));
        alert.addButtonWithTitle(&ns("Allow"));
        alert.addButtonWithTitle(&ns("Don\u{2019}t Allow"));
        alert.setShowsSuppressionButton(!private);
        if let Some(remember) = alert.suppressionButton() {
            remember.setTitle(&ns("Remember for this site"));
        }
        let allowed = alert.runModal() == NSAlertFirstButtonReturn;
        if !private && alert.suppressionButton().is_some_and(|b| b.state() == NSControlStateValueOn)
            && let Err(e) = store::set_permission(&ui.db, host, kind, allowed)
        {
            eprintln!("Permission write: {e}");
        }
        allowed
    }
    /// How a remembered answer is stored: the origin, plus the profile when it is not Personal,
    /// so Work and Personal never share one.
    pub fn permission_key(&self, origin: &str) -> String {
        match self.active_profile() {
            Some(p) if p != store::PERSONAL => format!("{origin} ({})", super::profile_name(&p)),
            _ => origin.to_owned(),
        }
    }
    /// The permission key of the page in front, or nothing for a blank or non-web page.
    pub fn active_permission_key(&self) -> String {
        let url = self.ui().entry.stringValue().to_string();
        if address(&url).is_none() || url == store::BLANK { String::new() } else { self.permission_key(&origin_of(&url)) }
    }
    pub fn forget_permissions(&self) {
        let host = self.active_permission_key();
        if !host.is_empty() {
            let _ = store::clear_permissions(&self.ui().db, &host);
            self.fill_privacy();
        }
    }
    /// A user name and password for a site that asks with HTTP authentication.
    pub fn ask_login(&self, host: &str, realm: &str) -> Option<(String, String)> {
        let m = self.mtm();
        let alert = NSAlert::new(m);
        // The server's own text is shown as a quote and kept short, because it can say anything,
        // and the page in front is named too, since the request may come from another server.
        let page = self.active_host();
        let from = if page.is_empty() || page == host_of(&format!("https://{host}/")) {
            String::new()
        } else {
            format!(" This request comes from a server used by {page}.")
        };
        alert.setMessageText(&ns(&format!("Sign in to {host}")));
        alert.setInformativeText(&ns(&if realm.is_empty() {
            format!("The server asks for a user name and password.{from}")
        } else {
            let realm: String = realm.chars().take(80).collect();
            format!("Text from the server: \u{201c}{realm}\u{201d}.{from}")
        }));
        alert.addButtonWithTitle(&ns("Sign In"));
        alert.addButtonWithTitle(&ns("Cancel"));
        let form = ui::flip(m, rect(0., 0., 280., 58.));
        let user = NSTextField::initWithFrame(NSTextField::alloc(m), rect(0., 0., 280., 24.));
        user.setPlaceholderString(Some(&ns("User name")));
        let secret = NSSecureTextField::initWithFrame(NSSecureTextField::alloc(m), rect(0., 32., 280., 24.));
        secret.setPlaceholderString(Some(&ns("Password")));
        unsafe { user.setNextKeyView(Some(&secret)) };
        form.addSubview(&user);
        form.addSubview(&secret);
        alert.setAccessoryView(Some(&form));
        alert.window().setInitialFirstResponder(Some(&user));
        (alert.runModal() == NSAlertFirstButtonReturn).then(|| (user.stringValue().to_string(), secret.stringValue().to_string()))
    }
    /// Turn typing in the address field into live suggestions, using the palette.
    pub fn suggest(&self) {
        if !settings::get().suggest {
            return;
        }
        let ui = self.ui();
        let text = ui.entry.stringValue();
        if text.is_empty() || !ui.palette.isHidden() {
            return;
        }
        ui.suggesting.set(true);
        ui.palette_typed.set(true);
        ui.palette_input.setStringValue(&text);
        ui.palette.setHidden(false);
        self.fill_palette();
        ui.window.makeFirstResponder(Some(&ui.palette_input));
        // Keep typing where the caret was, instead of replacing what is there.
        if let Some(editor) = ui.palette_input.currentEditor() {
            editor.setSelectedRange(NSRange::new(text.len(), 0));
        }
        ui.suggesting.set(false);
    }
}
/// A page in full screen can draw anything, a fake address bar or a system dialog included,
/// so whenever a page's own full-screen window appears fis names the site for a few seconds.
pub fn watch_full_screen(m: MainThreadMarker) {
    let seen = RcBlock::new(move |note: std::ptr::NonNull<NSNotification>| {
        let note = unsafe { note.as_ref() };
        let Some(window) = note.object().and_then(|o| o.downcast::<NSWindow>().ok()) else { return };
        // The browser window itself going full screen needs no notice.
        if windows().iter().any(|c| Retained::as_ptr(&c.ui().window) == Retained::as_ptr(&window)) {
            return;
        }
        let Some(here) = front() else { return };
        let host = here.active_host();
        if !host.is_empty() {
            full_screen_notice(m, &window, &host);
        }
    });
    let center = NSNotificationCenter::defaultCenter();
    let token = unsafe {
        center.addObserverForName_object_queue_usingBlock(Some(NSWindowDidEnterFullScreenNotification), None, Some(&NSOperationQueue::mainQueue()), &seen)
    };
    // The observer lives as long as fis does.
    std::mem::forget(token);
}
fn full_screen_notice(m: MainThreadMarker, over: &NSWindow, host: &str) {
    let text = ui::label(m, &format!("{host} is in full screen \u{00b7} Press Esc to exit"), 14., 0.23, &NSColor::whiteColor());
    text.sizeToFit();
    let (w, h) = (text.frame().size.width + 44., 40.);
    let area = over.frame();
    let place = rect(area.origin.x + (area.size.width - w) / 2., area.origin.y + area.size.height - h - 28., w, h);
    let notice = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(m), place, NSWindowStyleMask::Borderless, NSBackingStoreType::Buffered, false)
    };
    unsafe { notice.setReleasedWhenClosed(false) };
    notice.setOpaque(false);
    notice.setBackgroundColor(Some(&NSColor::clearColor()));
    notice.setIgnoresMouseEvents(true);
    notice.setHasShadow(true);
    let Some(content) = notice.contentView() else { return };
    ui::paint(&content, &ui::rgb(0x1c1f26, 0.92), h / 2.);
    text.setFrame(rect(22., (h - text.frame().size.height) / 2., w - 44., text.frame().size.height));
    content.addSubview(&text);
    unsafe { over.addChildWindow_ordered(&notice, NSWindowOrderingMode::Above) };
    let parent = over.retain();
    let hide = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| {
        parent.removeChildWindow(&notice);
        notice.orderOut(None);
    });
    unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(4.0, false, &hide) };
}
