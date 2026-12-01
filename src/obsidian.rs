//! Highlights and notes from reading mode, kept as Markdown notes in a folder the user
//! picks, usually an Obsidian vault. Each page is one note in a "fis" folder inside it,
//! rewritten whenever a highlight or note on that page changes. Private tabs never write.
use super::*;
use std::path::{Path, PathBuf};

const KEY: &str = "obsidian";
const FOLDER: &str = "fis";

/// A file name from a page title: no path separators or characters Obsidian rejects.
pub fn file_name(title: &str) -> String {
    let clean: String = title
        .chars()
        .map(|c| if "/\\:*?\"<>|#^[]".contains(c) || c.is_control() { ' ' } else { c })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean: String = clean.chars().take(90).collect();
    if clean.trim().is_empty() { "Untitled".into() } else { clean.trim().to_owned() }
}

/// The note for one page: front matter Obsidian reads as properties, then each highlight
/// as a quote with its note under it.
pub fn note(title: &str, url: &str, date: &str, list: &[store::Highlight]) -> String {
    let mut out = format!("---\nsource: \"{}\"\nsaved: {date}\ntags: [fis, highlights]\n---\n\n# {}\n\n", url.replace('"', "%22"), title.replace('\n', " "));
    for h in list {
        let quote = h.quote.split_whitespace().collect::<Vec<_>>().join(" ");
        out.push_str(&format!("> =={quote}==\n"));
        if !h.colour.is_empty() && h.colour != "yellow" {
            out.push_str(&format!("> *{}*\n", h.colour));
        }
        let note = h.note.trim();
        if !note.is_empty() {
            out.push('\n');
            for line in note.lines() {
                out.push_str(line.trim_end());
                out.push('\n');
            }
        }
        out.push('\n');
    }
    out.push_str(&format!("[Open the page]({url})\n"));
    out
}

/// The note for a PDF's marks: each highlight or underline as a quote with its page,
/// and each note on the page as text under the page it sits on.
pub fn pdf_note(title: &str, url: &str, date: &str, marks: &[(usize, String, bool)]) -> String {
    let mut out = format!("---\nsource: \"{}\"\nsaved: {date}\ntags: [fis, pdf]\n---\n\n# {}\n\n", url.replace('"', "%22"), title.replace('\n', " "));
    for (page, text, is_note) in marks {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            continue;
        }
        if *is_note {
            out.push_str(&format!("{text}\n*Note on page {page}*\n\n"));
        } else {
            out.push_str(&format!("> =={text}==\n> *Page {page}*\n\n"));
        }
    }
    out.push_str(&format!("[Open the PDF]({url})\n"));
    out
}

impl Controller {
    /// Run `act` with access to the chosen folder, if there is one.
    fn with_vault<T>(&self, act: impl FnOnce(&Path) -> T) -> Option<T> {
        let data = store::blob(&self.ui().db, KEY)?;
        let data = NSData::with_bytes(&data);
        let mut stale = objc2::runtime::Bool::NO;
        let url = unsafe {
            NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
                &data,
                NSURLBookmarkResolutionOptions::WithSecurityScope,
                None,
                &mut stale,
            )
        }
        .ok()?;
        let path = PathBuf::from(url.path()?.to_string());
        let open = unsafe { url.startAccessingSecurityScopedResource() };
        let result = act(&path);
        if open {
            unsafe { url.stopAccessingSecurityScopedResource() };
        }
        Some(result)
    }
    /// The chosen folder's name, for Settings.
    /// Whether the vault already has a note of that title in that folder under "fis".
    pub fn note_exists_in(&self, sub: &str, title: &str) -> bool {
        self.with_vault(|root| root.join(FOLDER).join(sub).join(format!("{}.md", file_name(title))).exists()).unwrap_or(false)
    }
    /// Whether a notes folder is chosen.
    pub fn has_vault(&self) -> bool {
        store::blob(&self.ui().db, KEY).is_some_and(|b| !b.is_empty())
    }
    pub fn vault_name(&self) -> Option<String> {
        self.with_vault(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
    }
    /// Settings: pick the vault, then write every saved highlight into it once.
    pub fn choose_vault(&self) {
        let m = self.mtm();
        let panel = NSOpenPanel::openPanel(m);
        panel.setCanChooseDirectories(true);
        panel.setCanChooseFiles(false);
        panel.setCanCreateDirectories(true);
        panel.setAllowsMultipleSelection(false);
        panel.setPrompt(Some(&ns("Use This Folder")));
        panel.setMessage(Some(&ns("Choose your Obsidian vault, or any folder. fis keeps one note per page in a folder named \u{201c}fis\u{201d} inside it.")));
        if panel.runModal() != NSModalResponseOK {
            return;
        }
        let Some(url) = panel.URL() else { return };
        let data = match url.bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
            NSURLBookmarkCreationOptions::WithSecurityScope,
            None,
            None,
        ) {
            Ok(d) => d,
            Err(e) => return self.tell("fis cannot keep using that folder", &e.localizedDescription().to_string()),
        };
        if let Err(e) = store::set_blob(&self.ui().db, KEY, &data.to_vec()) {
            return self.tell("The folder could not be saved", &e.to_string());
        }
        let pages: Vec<String> = {
            let mut urls: Vec<String> = store::all_highlights(&self.ui().db).unwrap_or_default().into_iter().map(|h| h.url).collect();
            urls.dedup();
            urls
        };
        for url in &pages {
            self.obsidian_write(url);
        }
        self.settings_refresh();
    }
    pub fn forget_vault(&self) {
        if let Err(e) = store::set_blob(&self.ui().db, KEY, &[]) {
            eprintln!("Obsidian folder: {e}");
        }
        self.settings_refresh();
    }
    /// Rewrite the note for one page from its saved highlights. A page with none left
    /// has its note removed, but only a note fis wrote for that page.
    pub fn obsidian_write(&self, url: &str) {
        let db = &self.ui().db;
        if store::blob(db, KEY).is_none() {
            return;
        }
        let list = store::highlights(db, url).unwrap_or_default();
        let title = store::page_title(db, url).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| host_of(url));
        let date: String = db.query_row("SELECT date('now','localtime')", [], |r| r.get(0)).unwrap_or_default();
        let text = note(&title, url, &date, &list);
        self.put_note(&title, url, (!list.is_empty()).then_some(text));
    }
    /// Write a note, from a PDF's marks, into the vault. Nothing happens without a vault.
    pub fn obsidian_write_pdf(&self, title: &str, url: &str, marks: &[(usize, String, bool)]) {
        let db = &self.ui().db;
        if store::blob(db, KEY).is_none() {
            return;
        }
        let date: String = db.query_row("SELECT date('now','localtime')", [], |r| r.get(0)).unwrap_or_default();
        self.put_note(title, url, (!marks.is_empty()).then(|| pdf_note(title, url, &date, marks)));
    }
    /// Put one page's note in the vault, or remove it when there is none. Only a note fis
    /// wrote for that same address is ever replaced or removed.
    fn put_note(&self, title: &str, url: &str, text: Option<String>) {
        self.put_note_in("", title, url, text);
    }
    /// The same, inside a folder under "fis", such as "Books".
    pub fn put_note_in(&self, sub: &str, title: &str, url: &str, text: Option<String>) {
        let source = format!("source: \"{}\"", url.replace('"', "%22"));
        let written = self.with_vault(|root| -> std::io::Result<()> {
            let folder = if sub.is_empty() { root.join(FOLDER) } else { root.join(FOLDER).join(sub) };
            std::fs::create_dir_all(&folder)?;
            let base = file_name(title);
            let mine = |p: &Path| std::fs::read_to_string(p).is_ok_and(|t| t.contains(&source));
            let mut path = folder.join(format!("{base}.md"));
            if path.exists() && !mine(&path) {
                path = folder.join(format!("{base} ({}).md", file_name(&host_of(url))));
            }
            match text {
                None => {
                    if mine(&path) {
                        std::fs::remove_file(&path)?;
                    }
                    Ok(())
                }
                Some(text) => std::fs::write(&path, text),
            }
        });
        if let Some(Err(e)) = written {
            eprintln!("Obsidian note: {e}");
            self.ui().notice.setStringValue(&ns("Could not save the note to your vault"));
        }
    }
}

#[test]
fn notes_read_well_in_obsidian() {
    let h = |quote: &str, colour: &str, note: &str| store::Highlight {
        id: 1,
        url: "https://a.example/p".into(),
        quote: quote.into(),
        prefix: String::new(),
        suffix: String::new(),
        colour: colour.into(),
        note: note.into(),
    };
    let text = note("Fish", "https://a.example/p", "2026-12-01", &[h("A fish is  an animal", "yellow", ""), h("gills", "blue", "Check this\nlater")]);
    assert!(text.starts_with("---\nsource: \"https://a.example/p\"\nsaved: 2026-12-01\n"));
    assert!(text.contains("# Fish\n\n> ==A fish is an animal==\n\n"));
    assert!(text.contains("> ==gills==\n> *blue*\n\nCheck this\nlater\n"));
    assert_eq!(file_name("a/b: c?"), "a b c");
    let pdf = pdf_note("attention", "file:///x/attention.pdf", "2026-12-01", &[(1, "based solely on\n attention".into(), false), (1, "The key idea".into(), true)]);
    assert!(pdf.contains("> ==based solely on attention==\n> *Page 1*\n"));
    assert!(pdf.contains("The key idea\n*Note on page 1*\n"));
    assert_eq!(file_name("   "), "Untitled");
}
