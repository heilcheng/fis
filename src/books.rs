//! Books from Goodreads, kept in the notes folder. On a Goodreads book page, File >
//! Save Book to Vault reads the schema.org Book data the page already carries (title,
//! authors, pages, rating, cover) in a separate content world, and writes a note for
//! the book into "fis/Books" in the vault. The first author becomes a link, so books
//! meet the highlights and notes from reading mode in Obsidian's graph. Nothing is
//! sent anywhere: the data is what the open page already shows.
use super::*;
use serde_json::Value;

const WORLD: &str = "fis-books";
const READ_BOOK: &str = r#"(() => {
  for (const s of document.querySelectorAll('script[type="application/ld+json"]')) {
    try {
      const all = [].concat(JSON.parse(s.textContent));
      const b = all.find((x) => x && x['@type'] === 'Book');
      if (b) return JSON.stringify(b);
    } catch (e) {}
  }
  return '';
})()"#;

/// A Goodreads page for one book.
pub fn is_book_page(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) else { return false };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    (host == "goodreads.com" || host.ends_with(".goodreads.com")) && path.starts_with("book/show/")
}

/// The book's address without the title slug or query, which Goodreads accepts as is.
fn short_address(url: &str) -> String {
    let base = url.split(['?', '#']).next().unwrap_or(url);
    match base.find("/book/show/") {
        Some(at) => {
            let id: String = base[at + 11..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if id.is_empty() { base.to_owned() } else { format!("{}/book/show/{id}", &base[..at]) }
        }
        None => base.to_owned(),
    }
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " "))
}

/// The note for one book, from its schema.org data.
pub fn book_note(book: &Value, url: &str, date: &str) -> Option<(String, String)> {
    let title = book.get("name")?.as_str()?.trim().to_owned();
    if title.is_empty() {
        return None;
    }
    let authors: Vec<String> = match book.get("author") {
        Some(Value::Array(list)) => list.iter().filter_map(|a| a.get("name").and_then(Value::as_str)).map(|s| s.trim().to_owned()).collect(),
        Some(a) => a.get("name").and_then(Value::as_str).map(|s| vec![s.trim().to_owned()]).unwrap_or_default(),
        None => Vec::new(),
    };
    let link = |name: &str| format!("[[{}]]", obsidian::file_name(name));
    let pages = book.get("numberOfPages").and_then(Value::as_u64);
    let rating = book.pointer("/aggregateRating/ratingValue").and_then(Value::as_f64);
    let ratings = book.pointer("/aggregateRating/ratingCount").and_then(Value::as_u64);
    let cover = book.get("image").and_then(Value::as_str);
    let address = short_address(url);

    let mut out = String::from("---\n");
    out.push_str(&format!("source: {}\n", quoted(&address)));
    out.push_str(&format!("title: {}\n", quoted(&title)));
    if let Some(first) = authors.first() {
        out.push_str(&format!("author: {}\n", quoted(&link(first))));
    }
    if let Some(p) = pages {
        out.push_str(&format!("pages: {p}\n"));
    }
    if let Some(r) = rating {
        out.push_str(&format!("goodreads_rating: {r}\n"));
    }
    if let Some(c) = cover {
        out.push_str(&format!("cover: {}\n", quoted(c)));
    }
    out.push_str(&format!("status: to-read\nsaved: {date}\ntags: [fis, book]\n---\n\n# {title}\n\n"));
    if !authors.is_empty() {
        let (first, rest) = authors.split_first().unwrap();
        out.push_str(&format!("By {}", link(first)));
        if !rest.is_empty() {
            out.push_str(&format!(", with {}", rest.join(", ")));
        }
        out.push_str(".\n\n");
    }
    let mut facts = Vec::new();
    if let Some(p) = pages {
        facts.push(format!("{p} pages"));
    }
    if let (Some(r), Some(n)) = (rating, ratings) {
        facts.push(format!("rated {r:.2} on Goodreads from {n} ratings"));
    }
    if !facts.is_empty() {
        let mut line = facts.join(", ");
        line[..1].make_ascii_uppercase();
        out.push_str(&format!("{line}.\n\n"));
    }
    out.push_str("## Notes\n\n\n[Open on Goodreads](");
    out.push_str(&address);
    out.push_str(")\n");
    Some((title, out))
}

impl Controller {
    /// File > Save Book to Vault.
    pub fn save_book(&self) {
        let ui = self.ui();
        let Some(view) = self.active_view() else { return };
        let url = unsafe { view.URL() }.and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default();
        if !is_book_page(&url) {
            return ui.notice.setStringValue(&ns("Open a book on Goodreads first"));
        }
        if self.active_profile().as_deref() == Some(store::PRIVATE) {
            return ui.notice.setStringValue(&ns("Private tabs do not save to your vault"));
        }
        if !self.has_vault() {
            return ui.notice.setStringValue(&ns("Choose a notes folder in Settings, General"));
        }
        let this = self.retain();
        let done = RcBlock::new(move |value: *mut AnyObject, _error: *mut NSError| {
            let json = unsafe { value.as_ref() }.and_then(|v| v.downcast_ref::<NSString>()).map(|s| s.to_string()).unwrap_or_default();
            let ui = this.ui();
            let book: Option<Value> = serde_json::from_str(&json).ok();
            let date: String = ui.db.query_row("SELECT date('now','localtime')", [], |r| r.get(0)).unwrap_or_default();
            match book.as_ref().and_then(|b| book_note(b, &url, &date)) {
                Some((title, _)) if this.note_exists_in("Books", &title) => {
                    // The note may hold the reader's own notes by now; it is never rewritten.
                    ui.notice.setStringValue(&ns(&format!("\u{201c}{title}\u{201d} is already in your vault")));
                }
                Some((title, text)) => {
                    this.put_note_in("Books", &title, &short_address(&url), Some(text));
                    ui.notice.setStringValue(&ns(&format!("Saved \u{201c}{title}\u{201d} to Books in your vault")));
                }
                None => ui.notice.setStringValue(&ns("This page has no book details to save")),
            }
        });
        unsafe {
            view.evaluateJavaScript_inFrame_inContentWorld_completionHandler(&ns(READ_BOOK), None, &WKContentWorld::worldWithName(&ns(WORLD), self.mtm()), Some(&done));
        }
    }
}

#[test]
fn books_from_goodreads() {
    assert!(is_book_page("https://www.goodreads.com/book/show/51893.Thus_Spoke_Zarathustra"));
    assert!(!is_book_page("https://www.goodreads.com/author/show/1938.Friedrich_Nietzsche"));
    assert!(!is_book_page("https://goodreads.com.evil.example/book/show/1"));
    assert_eq!(short_address("https://www.goodreads.com/book/show/51893.Thus_Spoke_Zarathustra?ac=1"), "https://www.goodreads.com/book/show/51893");
    let book: Value = serde_json::from_str(r#"{"@type":"Book","name":"Thus Spoke Zarathustra","image":"https://x.example/c.jpg","numberOfPages":327,"author":[{"name":"Friedrich Nietzsche"},{"name":"Walter Kaufmann"}],"aggregateRating":{"ratingValue":4.07,"ratingCount":186397}}"#).unwrap();
    let (title, note) = book_note(&book, "https://www.goodreads.com/book/show/51893.Thus_Spoke_Zarathustra", "2026-12-01").unwrap();
    assert_eq!(title, "Thus Spoke Zarathustra");
    assert!(note.contains("source: \"https://www.goodreads.com/book/show/51893\"\n"));
    assert!(note.contains("author: \"[[Friedrich Nietzsche]]\"\n"));
    assert!(note.contains("By [[Friedrich Nietzsche]], with Walter Kaufmann.\n"));
    assert!(note.contains("327 pages, rated 4.07 on Goodreads from 186397 ratings.\n"));
    assert!(note.contains("tags: [fis, book]"));
}
