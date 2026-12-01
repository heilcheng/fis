//! More than one browser window. Each window has its own controller, sidebar, card and
//! live pages. What they share (the session database, extensions, downloads, favourites)
//! sits in `Shared`. A tab belongs to one window at a time, recorded in its `window` column.
use super::*;

/// Build a window's controller and register it. It stays hidden until `present`.
pub fn make(m: MainThreadMarker, shared: &Rc<Shared>, number: i64) -> Retained<Controller> {
    let controller: Retained<Controller> = unsafe { msg_send![super(Controller::alloc(m).set_ivars(OnceCell::new())), init] };
    controller.ivars().set(build(m, &controller, shared.clone(), number)).ok().unwrap();
    controller.ui().window.setDelegate(Some(ProtocolObject::from_ref(&*controller)));
    WINDOWS.with_borrow_mut(|all| all.push(controller.clone()));
    controller
}
impl Controller {
    /// Fill the window from the session and put it on screen, beside `beside` if given.
    /// Put the window on screen with its sidebar, before any page is loaded. At launch
    /// this comes first, so fis appears at once while the blocklists and extensions it
    /// needs before the first page finish loading.
    pub fn reveal(&self, beside: Option<&NSWindow>) {
        let ui = self.ui();
        if ui.revealed.replace(true) {
            return;
        }
        self.show_pins();
        self.layout();
        self.refresh();
        ui.window.center();
        // The first window keeps the place it always had. Others remember theirs by number.
        let name = if ui.number == 1 { "FisMainWindow".to_owned() } else { format!("FisWindow{}", ui.number) };
        ui.window.setFrameAutosaveName(&ns(&name));
        if let Some(other) = beside {
            let f = other.frame();
            ui.window.setFrame_display(rect(f.origin.x + 28., f.origin.y - 28., f.size.width, f.size.height), false);
        }
        ui.window.makeKeyAndOrderFront(None);
        ui.window.displayIfNeeded();
    }
    pub fn present(&self, beside: Option<&NSWindow>) {
        self.reveal(beside);
        let ui = self.ui();
        let first = store::selected(&ui.db, ui.number).or_else(|| ui.ids.borrow().first().copied());
        match first {
            Some(id) => self.show(id),
            None => self.create(store::PERSONAL),
        }
        ui.window.makeKeyAndOrderFront(None);
        if !ui.home.isHidden() {
            ui.window.makeFirstResponder(Some(&ui.home_entry));
        }
    }
    /// File > New Window: a window with one new Personal tab, beside this one.
    pub fn new_window(&self) {
        let fresh = self.open_window();
        fresh.present(Some(&self.ui().window));
    }
    fn open_window(&self) -> Retained<Controller> {
        let ui = self.ui();
        let open: Vec<i64> = windows().iter().map(|w| w.ui().number).collect();
        let fresh = make(self.mtm(), &ui.shared, store::next_window(&ui.db, &open));
        fresh.extension_window_opened();
        fresh
    }
    /// The window became key: commands from the menu bar, other apps and extensions now
    /// come here.
    pub fn window_focused(&self) {
        let ui = self.ui();
        if ui.gone.get() {
            return;
        }
        FRONT.set(ui.number);
        NSApplication::sharedApplication(self.mtm()).setDelegate(Some(ProtocolObject::from_ref(self)));
        self.extension_window_focused();
    }
    /// The window is closing. The last window quits fis and keeps its tabs for next time.
    /// Any other window takes its tabs with it, as in Safari; they can still be reopened
    /// one at a time with Reopen Closed Tab.
    pub fn window_closed(&self) {
        let ui = self.ui();
        if ui.gone.get() || ui.quitting.get() || super::quitting() {
            return;
        }
        let others: Vec<_> = windows().into_iter().filter(|w| w.ui().number != ui.number).collect();
        let Some(next) = others.first().cloned() else {
            self.before_quit();
            NSApplication::sharedApplication(self.mtm()).terminate(None);
            return;
        };
        let mine: Vec<store::Tab> = store::tabs(&ui.db).unwrap_or_default().into_iter().filter(|t| t.window == ui.number).collect();
        for t in &mine {
            let view = ui.views.borrow_mut().remove(&t.id);
            if let Some(v) = view {
                self.retire(&v);
            }
            if t.id > 0 && t.url != store::BLANK {
                ui.closed.borrow_mut().push((t.profile.clone(), t.url.clone()));
            }
        }
        self.extension_tabs_closing(&mine.iter().map(|t| t.id).collect::<Vec<_>>());
        if let Err(e) = store::close_window(&ui.db, ui.number) {
            eprintln!("Close window: {e}");
        }
        ui.gone.set(true);
        self.extension_window_closed();
        if let Some(timer) = ui.timer.borrow_mut().take() {
            timer.invalidate();
        }
        if let Some(scene) = ui.scene.borrow_mut().take() {
            scene.removeFromSuperview();
        }
        ui.armed.borrow_mut().clear();
        ui.states.borrow_mut().clear();
        ui.last_used.borrow_mut().clear();
        if !store::tabs(&ui.db).unwrap_or_default().iter().any(|t| t.id < 0) {
            PROFILES.with_borrow_mut(|stores| stores.remove(store::PRIVATE));
        }
        // Delegates move to a window that is still open.
        let front = front().unwrap_or(next);
        front.window_focused();
    }
    /// Tabs > Move Tab to Other Window: the tab goes to the next window, or to a new one
    /// when this is the only window. A page keeps loading while it moves.
    pub fn move_to_other_window(&self, id: i64) {
        self.split_release(id);
        let ui = self.ui();
        let ids = ui.ids.borrow().clone();
        let Some(at) = ids.iter().position(|other| *other == id) else { return };
        let others: Vec<_> = windows().into_iter().filter(|w| w.ui().number != ui.number).collect();
        let existing = others.iter().find(|w| w.ui().number > ui.number).or(others.first()).cloned();
        if existing.is_none() && ids.len() < 2 {
            return ui.notice.setStringValue(&ns("This is the only tab, so there is nothing to move it away from"));
        }
        let profile = ui.db.query_row("SELECT profile FROM all_tabs WHERE id=?", [id], |r| r.get::<_, String>(0)).unwrap_or_default();
        let index = self.profile_tabs(&profile).iter().position(|other| *other == id).unwrap_or(0);
        let fresh = existing.is_none();
        // A reader belongs to the window it was opened in, so it closes before the move.
        self.reader_off(id);
        let dest = existing.unwrap_or_else(|| self.open_window());
        // Take the page out of this window without stopping it.
        let view = ui.views.borrow_mut().remove(&id);
        if let Some(v) = &view {
            unsafe {
                v.removeObserver_forKeyPath(self, &ns("title"));
                v.removeObserver_forKeyPath(self, &ns("estimatedProgress"));
            }
            v.removeFromSuperview();
        }
        let armed = ui.armed.borrow_mut().remove(&id);
        let state = ui.states.borrow_mut().remove(&id);
        let used = ui.last_used.borrow_mut().remove(&id);
        if let Err(e) = store::set_window(&ui.db, id, dest.ui().number) {
            eprintln!("Move tab: {e}");
            return;
        }
        let there = dest.ui();
        if let Some(v) = &view {
            dest.adopt(id, v);
        }
        if let Some(armed) = armed {
            there.armed.borrow_mut().insert(id, armed);
        }
        if let Some(state) = state {
            there.states.borrow_mut().insert(id, state);
        }
        if let Some(used) = used {
            there.last_used.borrow_mut().insert(id, used);
        }
        if fresh {
            dest.present(Some(&ui.window));
        } else {
            dest.refresh();
        }
        dest.show(id);
        there.window.makeKeyAndOrderFront(None);
        dest.extension_moved(id, self, index);
        // A window left with no tabs closes. Otherwise its neighbour comes forward.
        if ids.len() == 1 {
            ui.window.close();
        } else {
            self.refresh();
            self.after_leaving(id, &ids, Some(at));
        }
    }
}
