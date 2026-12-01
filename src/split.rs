//! Split view: two tabs of one window side by side, each taking half of the page area.
//! A tab dragged from the sidebar onto the page joins the one in front; the cross in the
//! top right corner of either half closes that half and gives the other the whole area.
use super::*;

/// The space between the two halves.
const GAP: f64 = 6.;

#[derive(Default)]
pub struct Split {
    /// The tabs on the left and on the right.
    pub pair: Cell<Option<(i64, i64)>>,
    /// The tab in front before the last press on a tab row.
    pub before: Cell<i64>,
    /// The tab row being dragged over the page, and whether its drop was already handled.
    dragging: Cell<i64>,
    pub consumed: Cell<bool>,
    closers: RefCell<Vec<Retained<NSButton>>>,
    hint: RefCell<Option<Retained<NSView>>>,
}

impl Controller {
    pub fn in_split(&self, id: i64) -> bool {
        self.ui().split.pair.get().is_some_and(|(l, r)| id == l || id == r)
    }
    /// Whether a tab is on screen: the one in front, or its partner in split view.
    pub fn on_screen(&self, id: i64) -> bool {
        id == self.ui().active.get() || self.in_split(id)
    }
    /// Show `other` beside the tab in front, on the right or on the left.
    pub fn split_with(&self, other: i64, right: bool) {
        let ui = self.ui();
        let active = ui.active.get();
        if other == active || !ui.ids.borrow().contains(&other) {
            return;
        }
        if !ui.home.isHidden() || self.active_view().is_none() {
            return ui.notice.setStringValue(&ns("Open a page in this tab first"));
        }
        let Ok((profile, url)) = ui
            .db
            .query_row("SELECT profile,url FROM all_tabs WHERE id=?", [other], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        else {
            return;
        };
        if url == store::BLANK && !ui.views.borrow().contains_key(&other) {
            return ui.notice.setStringValue(&ns("That tab has no page to show yet"));
        }
        self.split_leave();
        ui.split.pair.set(Some(if right { (active, other) } else { (other, active) }));
        let v = self.ensure(other, &profile, Some(&url));
        if unsafe { v.superview() }.is_none() {
            ui.card.addSubview_positioned_relativeTo(&v, NSWindowOrderingMode::Below, None);
        }
        v.setHidden(false);
        ui.last_used.borrow_mut().insert(other, Instant::now());
        self.layout_split();
        self.restyle();
    }
    /// The right-click menu of a tab row.
    pub fn tab_menu(&self, id: i64) -> Retained<NSMenu> {
        let m = self.mtm();
        let ui = self.ui();
        let menu = NSMenu::new(m);
        menu.setAutoenablesItems(false);
        let target: &AnyObject = self;
        let add = |title: &str, action: objc2::runtime::Sel, enabled: bool| {
            let item = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(m), &ns(title), Some(action), &ns("")) };
            unsafe { item.setTarget(Some(target)) };
            item.setTag(id as isize);
            item.setEnabled(enabled);
            menu.addItem(&item);
        };
        let paired = self.in_split(id);
        if paired {
            add("Close Split View", sel!(splitEnd:), true);
        } else {
            add("Open in Split View", sel!(splitWithTab:), id != ui.active.get());
        }
        menu.addItem(&NSMenuItem::separatorItem(m));
        let pinned = store::is_pinned(&ui.db, id);
        add(if pinned { "Unpin Tab" } else { "Pin Tab" }, sel!(unpinClicked:), id > 0);
        add("Move to Other Window", sel!(moveTabTagged:), true);
        menu.addItem(&NSMenuItem::separatorItem(m));
        add("Close Tab", sel!(closeClicked:), true);
        menu
    }
    /// Tabs > Split View with Next Tab.
    pub fn split_next(&self) {
        let ui = self.ui();
        if ui.split.pair.get().is_some() {
            return self.split_leave();
        }
        let ids = ui.ids.borrow().clone();
        let Some(at) = ids.iter().position(|id| *id == ui.active.get()) else { return };
        if ids.len() < 2 {
            return ui.notice.setStringValue(&ns("Open another tab to show beside this one"));
        }
        self.split_with(ids[(at + 1) % ids.len()], true);
    }
    /// End split view, keeping the tab in front.
    pub fn split_leave(&self) {
        let ui = self.ui();
        let Some((l, r)) = ui.split.pair.take() else { return };
        let keep = ui.active.get();
        for id in [l, r] {
            let Some(v) = ui.views.borrow().get(&id).cloned() else { continue };
            Self::frame_off(&v);
            if id == keep {
                v.setFrame(ui.card.bounds());
                v.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
            } else {
                v.setHidden(true);
                if lab("FIS_KEEP_ATTACHED").is_none() {
                    v.removeFromSuperview();
                }
            }
        }
        for b in ui.split.closers.borrow().iter() {
            b.setHidden(true);
        }
        self.restyle();
    }
    /// A tab is closing or leaving the window: if it is half of the split, the other half
    /// comes to the front and takes the whole area.
    pub fn split_release(&self, id: i64) {
        let ui = self.ui();
        let Some((l, r)) = ui.split.pair.get() else { return };
        if id != l && id != r {
            return;
        }
        let keep = if id == l { r } else { l };
        if ui.active.get() != keep {
            self.show(keep);
        }
        self.split_leave();
    }
    /// The cross on one half.
    pub fn split_close(&self, side: isize) {
        let Some((l, r)) = self.ui().split.pair.get() else { return };
        self.split_release(if side == 0 { l } else { r });
    }
    fn frame_off(v: &WKWebView) {
        if let Some(layer) = v.layer() {
            layer.setBorderWidth(0.);
            layer.setCornerRadius(0.);
        }
    }
    /// Place the two halves and their crosses. Called after any change to the card's size.
    pub fn layout_split(&self) {
        let ui = self.ui();
        let Some((l, r)) = ui.split.pair.get() else { return };
        let m = self.mtm();
        if ui.split.closers.borrow().is_empty() {
            let target: &AnyObject = self;
            for (tag, hint) in [(0, "Close the left side"), (1, "Close the right side")] {
                let b = ui::icon_button(m, "xmark.circle.fill", 15., hint, target, sel!(splitClose:));
                b.setTag(tag);
                ui.split.closers.borrow_mut().push(b);
            }
        }
        let bounds = ui.card.bounds();
        let half = ((bounds.size.width - GAP) / 2.).floor();
        let active = ui.active.get();
        let blue = ui::rgb(ui::BLUE, 0.9);
        for (side, (id, x, w)) in [(l, 0., half), (r, half + GAP, bounds.size.width - half - GAP)].into_iter().enumerate() {
            if let Some(v) = ui.views.borrow().get(&id) {
                v.setAutoresizingMask(NSAutoresizingMaskOptions::empty());
                v.setFrame(rect(x, 0., w, bounds.size.height));
                v.setHidden(false);
                v.setWantsLayer(true);
                if let Some(layer) = v.layer() {
                    // The half that has the address field and the keyboard gets a thin ring.
                    layer.setBorderWidth(if id == active { 2. } else { 0. });
                    layer.setBorderColor(Some(&blue.CGColor()));
                    layer.setCornerRadius(10.);
                    layer.setMasksToBounds(true);
                }
            }
            let b = ui.split.closers.borrow()[side].clone();
            if unsafe { b.superview() }.is_none() {
                ui.card.addSubview(&b);
            }
            b.setFrame(rect(x + w - 34., 10., 24., 24.));
            b.setHidden(false);
        }
    }
    /// A tab row is being dragged. Over the page, show which half it would take.
    pub fn tab_dragging(&self, row: &ui::Row) {
        let ui = self.ui();
        let point = ui.card.convertPoint_fromView(ui.window.mouseLocationOutsideOfEventStream(), None);
        let bounds = ui.card.bounds();
        let dragged = tag_of(row) as i64;
        ui.split.dragging.set(dragged);
        let base = ui.split.before.get();
        let over = dragged != base
            && ui.ids.borrow().contains(&base)
            && point.x >= 0.
            && point.y >= 0.
            && point.x <= bounds.size.width
            && point.y <= bounds.size.height;
        let hint = ui.split.hint.borrow_mut().get_or_insert_with(|| {
            let v = NSView::initWithFrame(NSView::alloc(self.mtm()), bounds);
            ui::paint(&v, &ui::rgb(ui::BLUE, 0.16), 12.);
            if let Some(layer) = v.layer() {
                layer.setBorderWidth(2.);
                layer.setBorderColor(Some(&ui::rgb(ui::BLUE, 0.8).CGColor()));
            }
            v
        }).clone();
        if !over {
            return hint.setHidden(true);
        }
        let half = (bounds.size.width / 2.).floor();
        let right = point.x >= half;
        hint.setFrame(rect(if right { half + 4. } else { 4. }, 4., half - 8., bounds.size.height - 8.));
        if unsafe { hint.superview() }.is_none() {
            ui.card.addSubview(&hint);
        }
        hint.setHidden(false);
    }
    /// A dragged tab row was let go. Returns true when it was dropped on the page and
    /// now shows beside the tab in front.
    pub fn tab_dropped_on_page(&self, row: &ui::Row) -> bool {
        let ui = self.ui();
        if ui.split.consumed.replace(false) {
            return true;
        }
        ui.split.dragging.set(tag_of(row) as i64);
        self.finish_drop()
    }
    /// The pointer was let go while a tab hovered over the page.
    fn finish_drop(&self) -> bool {
        let ui = self.ui();
        let Some(hint) = ui.split.hint.borrow().clone() else { return false };
        if hint.isHidden() {
            return false;
        }
        hint.setHidden(true);
        let right = hint.frame().origin.x > 10.;
        let (dragged, base) = (ui.split.dragging.get(), ui.split.before.get());
        // The press already brought the dragged tab forward; the one before goes back in
        // front and the dragged tab joins it.
        let pair = ui.split.pair.get();
        if pair.is_some_and(|(l, r)| (l == base || r == base) && (l == dragged || r == dragged)) {
            return true;
        }
        self.show(base);
        self.split_with(dragged, right);
        true
    }
}

/// Clicking in the half that is not in front brings it to the front, so the address
/// field, the buttons and the keyboard follow the pointer.
pub fn watch_clicks(m: MainThreadMarker) {
    let block = RcBlock::new(move |event: std::ptr::NonNull<NSEvent>| -> *mut NSEvent {
        let e = unsafe { event.as_ref() };
        if let Some(window) = e.window(m) {
            let found = windows().into_iter().find(|c| Retained::as_ptr(&c.ui().window) == Retained::as_ptr(&window));
            if let Some(c) = found
                && let Some((l, r)) = c.ui().split.pair.get()
            {
                let ui = c.ui();
                let point = ui.card.convertPoint_fromView(e.locationInWindow(), None);
                let target = [l, r].into_iter().find(|id| {
                    *id != ui.active.get()
                        && ui.views.borrow().get(id).is_some_and(|v| {
                            let f = v.frame();
                            point.x >= f.origin.x && point.x <= f.origin.x + f.size.width && point.y >= f.origin.y && point.y <= f.origin.y + f.size.height
                        })
                });
                if let Some(id) = target {
                    c.show(id);
                }
            }
        }
        event.as_ptr()
    });
    let monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::LeftMouseDown, &block) };
    std::mem::forget(monitor);
    // A tab let go over the page splits there, whichever view the release reaches.
    let released = RcBlock::new(move |event: std::ptr::NonNull<NSEvent>| -> *mut NSEvent {
        let e = unsafe { event.as_ref() };
        if let Some(window) = e.window(m)
            && let Some(c) = windows().into_iter().find(|c| Retained::as_ptr(&c.ui().window) == Retained::as_ptr(&window))
            && c.finish_drop()
        {
            c.ui().split.consumed.set(true);
            c.refresh();
        }
        event.as_ptr()
    });
    let monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::LeftMouseUp, &released) };
    std::mem::forget(monitor);
}
