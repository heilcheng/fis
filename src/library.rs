//! The history and bookmarks window, saving the current page, and importing bookmarks.
use super::*;

const WIDTH: f64 = 560.;
const HEIGHT: f64 = 640.;
const TOP: f64 = 52.;

/// What one line of the list stands for, so a click on its tag can find the page again.
pub enum Line {
    /// A day or a folder. A day can be deleted as a whole.
    Header { day: Option<String> },
    Page { url: String, bookmark: Option<i64> },
}
pub struct Library {
    window: Retained<NSWindow>,
    tabs: Retained<NSSegmentedControl>,
    search: Retained<NSTextField>,
    scroll: Retained<NSScrollView>,
    lines: RefCell<Vec<Line>>,
}
impl Library {
    pub fn is_search(&self, field: &NSTextField) -> bool {
        std::ptr::eq(&*self.search, field)
    }
}

impl Controller {
    /// Show the window on History (0) or Bookmarks (1).
    pub fn open_library(&self, tab: isize) {
        let ui = self.ui();
        if let Some(library) = &*ui.library.borrow() {
            library.tabs.setSelectedSegment(tab);
            library.window.makeKeyAndOrderFront(None);
        } else {
            self.build_library(tab);
        }
        self.fill_library();
    }
    fn build_library(&self, tab: isize) {
        let ui = self.ui();
        let m = self.mtm();
        let target: &AnyObject = self;
        let frame = rect(0., 0., WIDTH, HEIGHT);
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(m),
                frame,
                NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&ns("History and Bookmarks"));
        window.setAppearance(ui::appearance().as_deref());
        let root = ui::flip(m, frame);
        ui::paint(&root, &ui::rgb(0x101820, 1.0), 0.);
        window.setContentView(Some(&root));
        let labels = NSArray::from_retained_slice(&[ns("History"), ns("Bookmarks")]);
        let tabs = unsafe {
            NSSegmentedControl::segmentedControlWithLabels_trackingMode_target_action(
                &labels,
                NSSegmentSwitchTracking::SelectOne,
                Some(target),
                Some(sel!(libraryTab:)),
                m,
            )
        };
        tabs.setFrame(rect(20., 14., 190., 24.));
        tabs.setSelectedSegment(tab);
        root.addSubview(&tabs);
        let search = NSTextField::initWithFrame(NSTextField::alloc(m), rect(224., 13., WIDTH - 224. - 20., 26.));
        search.setPlaceholderString(Some(&ns("Search")));
        search.setBezeled(true);
        unsafe { search.setDelegate(Some(ProtocolObject::from_ref(self))) };
        root.addSubview(&search);
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(m), rect(0., TOP, WIDTH, HEIGHT - TOP));
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        scroll.setScrollerStyle(NSScrollerStyle::Overlay);
        scroll.setDocumentView(Some(&ui::flip(m, rect(0., 0., WIDTH, 10.))));
        root.addSubview(&scroll);
        window.center();
        window.makeKeyAndOrderFront(None);
        window.makeFirstResponder(Some(&search));
        *ui.library.borrow_mut() = Some(Library { window, tabs, search, scroll, lines: Default::default() });
    }
    /// Draw the list again for the chosen tab and search text, keeping the scroll position.
    pub fn fill_library(&self) {
        let ui = self.ui();
        let m = self.mtm();
        let target: &AnyObject = self;
        let guard = ui.library.borrow();
        let Some(library) = &*guard else { return };
        let text = library.search.stringValue().to_string();
        let text = text.trim();
        let history = library.tabs.selectedSegment() == 0;
        let list = ui::flip(m, rect(0., 0., WIDTH, 10.));
        let mut lines: Vec<Line> = Vec::new();
        let y = Cell::new(6.);
        let header = |title: &str, day: Option<String>, at: usize| {
            let l = ui::label(m, title, 12., ui::SEMIBOLD, &ui::rgb(ui::MIST, 1.0));
            l.setFrame(rect(24., y.get() + 8., 300., 16.));
            list.addSubview(&l);
            if day.is_some() {
                let b = unsafe { NSButton::buttonWithTitle_target_action(&ns("Delete This Day"), Some(target), Some(sel!(libraryDeleteDay:)), m) };
                b.setControlSize(NSControlSize::Small);
                b.setFont(Some(&NSFont::systemFontOfSize(11.)));
                b.setTag(at as isize);
                b.setFrame(rect(WIDTH - 20. - 110., y.get() + 3., 110., 22.));
                list.addSubview(&b);
            }
            y.set(y.get() + 30.);
            Line::Header { day }
        };
        let page = |title: &str, url: &str, bookmark: Option<i64>, at: usize| {
            let row = ui::Row::new(m, rect(10., y.get(), WIDTH - 20., 30.), at as isize, 7., 0., target, sel!(libraryOpen:));
            let host = host_of(url);
            let mark = self.site_icon(&host, 16.).unwrap_or_else(|| ui::plain_mark(m, "globe", 16.));
            mark.setFrame(rect(10., 7., 16., 16.));
            row.addSubview(&mark);
            let name = if title.is_empty() { url } else { title };
            let l = ui::label(m, name, 12.5, ui::REGULAR, &ui::rgb(ui::FROST, 0.95));
            l.setFrame(rect(36., 7., WIDTH - 20. - 36. - 160. - 36., 16.));
            row.addSubview(&l);
            let detail = ui::label(m, &host, 11., ui::REGULAR, &ui::rgb(ui::FROST, 0.42));
            detail.setAlignment(NSTextAlignment::Right);
            detail.setFrame(rect(WIDTH - 20. - 36. - 150., 8., 150., 14.));
            row.addSubview(&detail);
            let remove = ui::icon_button(m, "xmark", 10., "Delete", target, sel!(libraryDelete:));
            remove.setTag(at as isize);
            remove.setFrame(rect(WIDTH - 20. - 30., 3., 24., 24.));
            row.addSubview(&remove);
            row.set_accessory(&remove);
            list.addSubview(&row);
            y.set(y.get() + 30.);
            Line::Page { url: url.to_owned(), bookmark }
        };
        if history {
            let (today, yesterday) = store::today_and_yesterday(&ui.db).unwrap_or_default();
            for (day, pages) in store::history_by_day(&ui.db, text, 500).unwrap_or_default() {
                let name = if day == today { "Today" } else if day == yesterday { "Yesterday" } else { day.as_str() };
                let head = header(name, Some(day.clone()), lines.len());
                lines.push(head);
                for (url, title) in pages {
                    let line = page(&title, &url, None, lines.len());
                    lines.push(line);
                }
            }
        } else {
            let mut folder: Option<String> = None;
            for b in store::bookmarks(&ui.db, text).unwrap_or_default() {
                if folder.as_deref() != Some(b.folder.as_str()) {
                    let head = header(if b.folder.is_empty() { "Bookmarks" } else { &b.folder }, None, lines.len());
                    lines.push(head);
                    folder = Some(b.folder.clone());
                }
                let line = page(&b.title, &b.url, Some(b.id), lines.len());
                lines.push(line);
            }
        }
        if lines.is_empty() {
            let nothing = match (history, text.is_empty()) {
                (_, false) => "No matches.",
                (true, true) => "No history yet.",
                (false, true) => "No bookmarks yet. Use Bookmark This Page or File, Import Bookmarks.",
            };
            let l = ui::label(m, nothing, 12.5, ui::REGULAR, &ui::rgb(ui::FROST, 0.5));
            l.setFrame(rect(24., 16., WIDTH - 48., 16.));
            list.addSubview(&l);
            y.set(40.);
        }
        list.setFrame(rect(0., 0., WIDTH, y.get() + 10.));
        let keep = library.scroll.contentView().bounds().origin.y;
        library.scroll.setDocumentView(Some(&list));
        let clip = library.scroll.contentView();
        clip.scrollToPoint(NSPoint::new(0., keep.min((y.get() + 10. - (HEIGHT - TOP)).max(0.))));
        library.scroll.reflectScrolledClipView(&clip);
        *library.lines.borrow_mut() = lines;
    }
    pub fn is_library_search(&self, note: &NSNotification) -> bool {
        let Some(object) = (unsafe { note.object() }) else { return false };
        let Some(field) = object.downcast_ref::<NSTextField>() else { return false };
        self.ui().library.borrow().as_ref().is_some_and(|l| l.is_search(field))
    }
    /// The page behind a line, if the line is one.
    fn library_page(&self, tag: isize) -> Option<(String, Option<i64>)> {
        let guard = self.ui().library.borrow();
        match guard.as_ref()?.lines.borrow().get(tag as usize)? {
            Line::Page { url, bookmark } => Some((url.clone(), *bookmark)),
            Line::Header { .. } => None,
        }
    }
    pub fn library_open(&self, tag: isize) {
        // The library is shared, so its pages open in the browser window in front.
        if let Some((url, _)) = self.library_page(tag) {
            let here = front().unwrap_or_else(|| self.retain());
            here.ui().window.makeKeyAndOrderFront(None);
            here.navigate(&url);
        }
    }
    pub fn library_delete(&self, tag: isize) {
        let ui = self.ui();
        let Some((url, bookmark)) = self.library_page(tag) else { return };
        let done = match bookmark {
            Some(id) => store::remove_bookmark(&ui.db, id),
            None => store::delete_visit(&ui.db, &url),
        };
        if let Err(e) = done {
            eprintln!("Library delete: {e}");
        }
        self.fill_library();
    }
    pub fn library_delete_day(&self, tag: isize) {
        let ui = self.ui();
        let day = ui.library.borrow().as_ref().and_then(|l| match l.lines.borrow().get(tag as usize)? {
            Line::Header { day } => day.clone(),
            Line::Page { .. } => None,
        });
        if let Some(day) = day {
            if let Err(e) = store::delete_day(&ui.db, &day) {
                eprintln!("Delete day: {e}");
            }
            self.fill_library();
        }
    }

    /// Bookmark the page in the address field.
    pub fn bookmark_page(&self) {
        let ui = self.ui();
        let url = ui.entry.stringValue().to_string();
        if address(&url).is_none() || url == store::BLANK {
            return;
        }
        let title = ui.window.title().to_string();
        let title = if title.is_empty() { host_of(&url) } else { title };
        if let Err(e) = store::add_bookmark(&ui.db, "", &title, &url) {
            eprintln!("Bookmark: {e}");
        }
        self.fill_library();
    }
    /// Ask for an export file and add what it holds. The panel is what grants access to it.
    pub fn import_bookmarks(&self) {
        let m = self.mtm();
        let panel = NSOpenPanel::openPanel(m);
        panel.setCanChooseFiles(true);
        panel.setCanChooseDirectories(false);
        panel.setAllowsMultipleSelection(false);
        panel.setMessage(Some(&ns("Choose Safari's Bookmarks.plist, Chrome's Bookmarks file, or a bookmarks HTML export from Firefox or any other browser.")));
        panel.setPrompt(Some(&ns("Import")));
        if panel.runModal() != NSModalResponseOK {
            return;
        }
        let Some(path) = panel.URL().and_then(|u| u.path()) else { return };
        let summary = match std::fs::read(path.to_string()) {
            Err(e) => ("Could not read that file".to_owned(), e.to_string()),
            Ok(bytes) => {
                let items = import::parse(&bytes);
                if items.is_empty() {
                    ("No bookmarks found".to_owned(), "The file is not a Safari, Chrome or HTML bookmarks export, or holds no web addresses.".to_owned())
                } else {
                    match store::import_bookmarks(&self.ui().db, &items) {
                        Ok(added) => ("Bookmarks imported".to_owned(), format!("{added} added. {} were already saved.", items.len() - added)),
                        Err(e) => ("Could not save the bookmarks".to_owned(), e.to_string()),
                    }
                }
            }
        };
        let alert = NSAlert::new(m);
        alert.setMessageText(&ns(&summary.0));
        alert.setInformativeText(&ns(&summary.1));
        alert.addButtonWithTitle(&ns("OK"));
        alert.runModal();
        self.fill_library();
    }
}
