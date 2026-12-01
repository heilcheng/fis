//! Your own files in tabs, and marking up PDFs.
//!
//! File > Open File puts a file you choose in a tab: a PDF, a page, an image or
//! text, shown by WebKit like any other page, in split view too. fis keeps a
//! security-scoped bookmark for each file, so the tab still opens after a
//! relaunch inside the App Sandbox, and nothing else on disk is reachable.
//!
//! File > Mark Up PDF lays Apple's PDFKit over the tab (over its half, in split
//! view): highlight or underline what you select, add a note, and save the
//! marks back into the file.
use super::*;
use objc2_pdf_kit::{PDFAnnotation, PDFAnnotationSubtypeFreeText, PDFAnnotationSubtypeHighlight, PDFAnnotationSubtypeUnderline, PDFDisplayBox, PDFDocument, PDFView};
use std::cell::RefCell;

const PREFIX: &str = "file:";

thread_local! {
    /// The markup layer on each tab that has one, by tab id.
    static MARKUP: RefCell<HashMap<i64, (Retained<PDFView>, Retained<NSURL>)>> = RefCell::new(HashMap::new());
    /// Tabs whose marks have not been written to the file yet.
    static UNSAVED: RefCell<std::collections::HashSet<i64>> = RefCell::new(std::collections::HashSet::new());
}

/// Whether an address is one of the user's own files.
pub fn is_file(url: &str) -> bool {
    url.starts_with("file:///")
}

/// A file's name for its tab, from its address.
pub fn file_name(url: &str) -> String {
    NSURL::URLWithString(&ns(url)).and_then(|u| u.lastPathComponent()).map(|n| n.to_string()).unwrap_or_else(|| url.to_owned())
}

/// The file behind an address, with sandbox access open for the rest of the run.
pub fn file_access(db: &Connection, url: &str) -> Option<Retained<NSURL>> {
    let data = store::blob(db, &format!("{PREFIX}{url}"))?;
    let data = NSData::with_bytes(&data);
    let mut stale = objc2::runtime::Bool::NO;
    let u = unsafe { NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(&data, NSURLBookmarkResolutionOptions::WithSecurityScope, None, &mut stale) }.ok()?;
    // Access stays open while fis runs: the tab may reload or be marked up.
    let _ = unsafe { u.startAccessingSecurityScopedResource() };
    Some(u)
}

impl Controller {
    /// File > Open File.
    pub fn open_file(&self) {
        let m = self.mtm();
        let panel = NSOpenPanel::openPanel(m);
        panel.setCanChooseFiles(true);
        panel.setCanChooseDirectories(false);
        panel.setAllowsMultipleSelection(true);
        panel.setMessage(Some(&ns("Open PDFs, pages, images or text in fis.")));
        if panel.runModal() != NSModalResponseOK {
            return;
        }
        let profile = self.active_profile().filter(|p| p != store::PRIVATE).unwrap_or_else(|| store::PERSONAL.to_owned());
        let mut last = None;
        for url in panel.URLs().iter() {
            let Some(text) = url.absoluteString().map(|s| s.to_string()) else { continue };
            match url.bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(NSURLBookmarkCreationOptions::WithSecurityScope, None, None) {
                Ok(data) => {
                    if let Err(e) = store::set_blob(&self.ui().db, &format!("{PREFIX}{text}"), &data.to_vec()) {
                        eprintln!("File bookmark: {e}");
                    }
                }
                Err(e) => eprintln!("File bookmark: {}", e.localizedDescription()),
            }
            match store::add_in(&self.ui().db, self.ui().number, &profile, &text) {
                Ok(id) => last = Some(id),
                Err(e) => eprintln!("Open file: {e}"),
            }
        }
        self.refresh();
        if let Some(id) = last {
            self.show(id);
        }
    }

    /// Lab only: open a file at a path fis can already read, as Open File would.
    pub fn debug_open_file(&self, path: &str) {
        let url = NSURL::fileURLWithPath(&ns(path));
        let Some(text) = url.absoluteString().map(|s| s.to_string()) else { return };
        if let Ok(data) = url.bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(NSURLBookmarkCreationOptions::WithSecurityScope, None, None) {
            let _ = store::set_blob(&self.ui().db, &format!("{PREFIX}{text}"), &data.to_vec());
        }
        if let Ok(id) = store::add_in(&self.ui().db, self.ui().number, store::PERSONAL, &text) {
            self.refresh();
            self.show(id);
        }
    }

    /// Load one of the user's files into a page.
    pub fn load_file(&self, view: &WKWebView, url: &str) {
        match file_access(&self.ui().db, url) {
            Some(u) => unsafe {
                view.loadFileURL_allowingReadAccessToURL(&u, &u);
            },
            None => self.ui().notice.setStringValue(&ns("Open the file again from File, Open File")),
        }
    }

    /// File > Mark Up PDF: lay PDFKit over the tab in front, or take it away and reload.
    pub fn toggle_markup(&self) {
        let ui = self.ui();
        let id = ui.active.get();
        if MARKUP.with_borrow(|m| m.contains_key(&id)) {
            // Leaving mark up keeps the marks, as Preview does: unsaved ones are written first.
            if UNSAVED.with_borrow(|u| u.contains(&id)) {
                self.markup_save();
            }
            let Some((pdf, _)) = MARKUP.with_borrow_mut(|m| m.remove(&id)) else { return };
            pdf.removeFromSuperview();
            if let Some(v) = self.active_view() {
                unsafe { v.reload() };
            }
            return;
        }
        let url: String = ui.db.query_row("SELECT url FROM all_tabs WHERE id=?", [id], |r| r.get(0)).unwrap_or_default();
        if !is_file(&url) || !url.to_ascii_lowercase().ends_with(".pdf") {
            return ui.notice.setStringValue(&ns("Mark up works on PDFs you open with File, Open File"));
        }
        let (Some(file), Some(view)) = (file_access(&ui.db, &url), self.active_view()) else { return };
        let Some(doc) = (unsafe { PDFDocument::initWithURL(PDFDocument::alloc(), &file) }) else {
            return ui.notice.setStringValue(&ns("This PDF could not be opened for mark up"));
        };
        let m = self.mtm();
        let pdf = unsafe { PDFView::initWithFrame(PDFView::alloc(m), view.bounds()) };
        unsafe {
            pdf.setDocument(Some(&doc));
            pdf.setAutoScales(true);
        }
        pdf.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        // The layer lives inside the page's own view, so it follows split view.
        view.addSubview(&pdf);
        self.markup_bar(&pdf, id);
        MARKUP.with_borrow_mut(|mk| mk.insert(id, (pdf, file)));
    }

    /// The small bar of tools at the top of a markup layer.
    fn markup_bar(&self, pdf: &PDFView, id: i64) {
        let m = self.mtm();
        // PDFKit's view counts y upward, so the bar is placed from the top edge.
        let top = pdf.bounds().size.height - 48.;
        let bar = ui::flip(m, rect(12., top, 372., 36.));
        bar.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMaxXMargin | NSAutoresizingMaskOptions::ViewMinYMargin);
        ui::glass(m, &bar, 18., &ui::rgb(0x1c1f26, 0.92));
        let target: &AnyObject = self;
        let mut x = 6.;
        for (label, action) in [("Highlight", sel!(markupHighlight:)), ("Underline", sel!(markupUnderline:)), ("Note", sel!(markupNote:)), ("Save", sel!(markupSave:)), ("Done", sel!(markupDone:))] {
            let b = unsafe { NSButton::buttonWithTitle_target_action(&ns(label), Some(target), Some(action), m) };
            b.setBordered(false);
            b.setTag(id as isize);
            b.sizeToFit();
            let w = b.frame().size.width + 14.;
            b.setFrame(rect(x, 4., w, 28.));
            bar.addSubview(&b);
            x += w + 2.;
        }
        let mut f = bar.frame();
        f.size.width = x + 4.;
        bar.setFrame(f);
        pdf.addSubview(&bar);
    }

    fn markup_of(&self) -> Option<(Retained<PDFView>, Retained<NSURL>)> {
        let id = self.ui().active.get();
        MARKUP.with_borrow(|m| m.get(&id).cloned())
    }

    /// Mark the current selection, line by line, as a highlight or an underline.
    pub fn markup_mark(&self, underline: bool) {
        let Some((pdf, _)) = self.markup_of() else { return };
        let Some(selection) = (unsafe { pdf.currentSelection() }) else {
            return self.ui().notice.setStringValue(&ns("Select some text in the PDF first"));
        };
        let kind = unsafe { if underline { PDFAnnotationSubtypeUnderline } else { PDFAnnotationSubtypeHighlight } };
        let colour = if underline { NSColor::systemBlueColor() } else { NSColor::systemYellowColor().colorWithAlphaComponent(0.5) };
        for line in unsafe { selection.selectionsByLine() }.iter() {
            for page in unsafe { line.pages() }.iter() {
                let bounds = unsafe { line.boundsForPage(&page) };
                let mark = unsafe { PDFAnnotation::initWithBounds_forType_withProperties(PDFAnnotation::alloc(), bounds, kind, None) };
                unsafe {
                    mark.setColor(&colour);
                    page.addAnnotation(&mark);
                }
            }
        }
        unsafe { pdf.setCurrentSelection_animate(None, false) };
        UNSAVED.with_borrow_mut(|u| u.insert(self.ui().active.get()));
    }

    /// Put a note on the page in view, near its top left.
    pub fn markup_note(&self) {
        let Some((pdf, _)) = self.markup_of() else { return };
        let Some(text) = self.ask_text("Add a note", "It is placed at the top of the page in view.", "") else { return };
        let text = text.to_string();
        if text.trim().is_empty() {
            return;
        }
        let Some(page) = (unsafe { pdf.currentPage() }) else { return };
        let page_box = unsafe { page.boundsForBox(PDFDisplayBox::MediaBox) };
        let bounds = rect(page_box.origin.x + 36., page_box.origin.y + page_box.size.height - 96., 220., 60.);
        let note = unsafe { PDFAnnotation::initWithBounds_forType_withProperties(PDFAnnotation::alloc(), bounds, PDFAnnotationSubtypeFreeText, None) };
        unsafe {
            note.setContents(Some(&ns(&text)));
            note.setColor(&NSColor::systemYellowColor().colorWithAlphaComponent(0.85));
            page.addAnnotation(&note);
        }
        UNSAVED.with_borrow_mut(|u| u.insert(self.ui().active.get()));
    }

    /// Keep the marks as a note in the Obsidian vault too, when one is chosen: every
    /// highlight and underline with its page, and every note.
    fn markup_to_vault(&self, doc: &PDFDocument, file: &NSURL) {
        let mut marks: Vec<(usize, String, bool)> = Vec::new();
        for index in 0..unsafe { doc.pageCount() } {
            let Some(page) = (unsafe { doc.pageAtIndex(index) }) else { continue };
            // A highlight over several lines is one mark per line; the line just below
            // the previous one, of the same kind, continues the same quote.
            let mut last: Option<(String, NSRect)> = None;
            for mark in unsafe { page.annotations() }.iter() {
                let kind = unsafe { mark.r#type() }.map(|t| t.to_string()).unwrap_or_default();
                let text = match kind.as_str() {
                    "Highlight" | "Underline" => unsafe { page.selectionForRect(mark.bounds()) }.and_then(|s| unsafe { s.string() }).map(|s| s.to_string()),
                    "FreeText" | "Text" => unsafe { mark.contents() }.map(|s| s.to_string()),
                    _ => None,
                };
                let Some(text) = text else { continue };
                let bounds = unsafe { mark.bounds() };
                let is_note = !matches!(kind.as_str(), "Highlight" | "Underline");
                let follows = last.as_ref().is_some_and(|(k, b)| {
                    let drop = b.origin.y - bounds.origin.y;
                    !is_note && *k == kind && drop > 0. && drop < b.size.height * 2.2
                });
                match marks.last_mut() {
                    Some(prev) if follows => {
                        prev.1.push(' ');
                        prev.1.push_str(&text);
                    }
                    _ => marks.push((index + 1, text, is_note)),
                }
                last = Some((kind, bounds));
            }
        }
        let url = file.absoluteString().map(|s| s.to_string()).unwrap_or_default();
        let title = unsafe { file.URLByDeletingPathExtension() }.and_then(|u| u.lastPathComponent()).map(|s| s.to_string()).unwrap_or_else(|| file_name(&url));
        self.obsidian_write_pdf(&title, &url, &marks);
    }

    /// Write the marks into the file.
    pub fn markup_save(&self) {
        let Some((pdf, file)) = self.markup_of() else { return };
        let Some(doc) = (unsafe { pdf.document() }) else { return };
        let saved = unsafe { doc.writeToURL(&file) };
        if saved {
            UNSAVED.with_borrow_mut(|u| u.remove(&self.ui().active.get()));
            self.markup_to_vault(&doc, &file);
        }
        self.ui().notice.setStringValue(&ns(if saved { "Saved the marks into the PDF" } else { "The PDF could not be saved" }));
    }
}
