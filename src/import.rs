//! Bookmark import. Each parser turns the bytes of an export into (folder, title, address)
//! rows. Nothing here touches the disk or the database.
use serde_json::Value;
use std::collections::HashSet;

pub type Item = (String, String, String);

/// Read a Safari plist, a Chrome `Bookmarks` file or a Netscape HTML export, found by content.
/// Only http and https addresses are kept, and each address once.
pub fn parse(bytes: &[u8]) -> Vec<Item> {
    let head = bytes.iter().copied().skip_while(u8::is_ascii_whitespace).take(8).collect::<Vec<u8>>();
    let found = if head.starts_with(b"{") {
        chrome(bytes)
    } else if head.starts_with(b"bplist") || head.starts_with(b"<?xml") || head.starts_with(b"<plist") {
        safari(bytes)
    } else {
        html(&String::from_utf8_lossy(bytes))
    };
    let mut seen = HashSet::new();
    found
        .into_iter()
        .filter(|(_, _, url)| (url.starts_with("http://") || url.starts_with("https://")) && seen.insert(url.clone()))
        .map(|(folder, title, url)| {
            let title = if title.trim().is_empty() { url.clone() } else { title.trim().to_owned() };
            (folder, title, url)
        })
        .collect()
}
fn join(folder: &str, name: &str) -> String {
    match (folder.is_empty(), name.is_empty()) {
        (_, true) => folder.to_owned(),
        (true, false) => name.to_owned(),
        _ => format!("{folder} / {name}"),
    }
}

/// Safari's Bookmarks.plist, in binary or XML form.
pub fn safari(bytes: &[u8]) -> Vec<Item> {
    let Ok(root) = plist::Value::from_reader(std::io::Cursor::new(bytes)) else { return Vec::new() };
    let mut out = Vec::new();
    if let Some(root) = root.as_dictionary() {
        safari_node(root, "", &mut out);
    }
    out
}
fn safari_node(node: &plist::Dictionary, folder: &str, out: &mut Vec<Item>) {
    let text = |key: &str| node.get(key).and_then(|v| v.as_string());
    match text("WebBookmarkType") {
        Some("WebBookmarkTypeLeaf") => {
            let title = node.get("URIDictionary").and_then(|d| d.as_dictionary()).and_then(|d| d.get("title")).and_then(|t| t.as_string());
            if let Some(url) = text("URLString") {
                out.push((folder.to_owned(), title.unwrap_or("").to_owned(), url.to_owned()));
            }
        }
        _ => {
            // The reading list is not a bookmark folder.
            let name = match text("Title") {
                Some("com.apple.ReadingList") => return,
                Some("BookmarksBar") => "Favorites",
                Some("BookmarksMenu") => "Bookmarks Menu",
                Some(name) => name,
                None => "",
            };
            let inside = join(folder, name);
            for child in node.get("Children").and_then(|c| c.as_array()).into_iter().flatten() {
                if let Some(child) = child.as_dictionary() {
                    safari_node(child, &inside, out);
                }
            }
        }
    }
}

/// Chrome's `Bookmarks` file, which Edge, Brave and Arc share.
pub fn chrome(bytes: &[u8]) -> Vec<Item> {
    let Ok(root) = serde_json::from_slice::<Value>(bytes) else { return Vec::new() };
    let mut out = Vec::new();
    for key in ["bookmark_bar", "other", "synced"] {
        if let Some(node) = root.pointer(&format!("/roots/{key}")) {
            chrome_node(node, "", &mut out);
        }
    }
    out
}
fn chrome_node(node: &Value, folder: &str, out: &mut Vec<Item>) {
    let text = |key: &str| node.get(key).and_then(Value::as_str).unwrap_or("");
    match text("type") {
        "url" => out.push((folder.to_owned(), text("name").to_owned(), text("url").to_owned())),
        "folder" => {
            let inside = join(folder, text("name"));
            for child in node.get("children").and_then(Value::as_array).into_iter().flatten() {
                chrome_node(child, &inside, out);
            }
        }
        _ => {}
    }
}

/// A Netscape bookmarks file: `<DT><H3>` names a folder and `<DT><A HREF>` a page.
pub fn html(text: &str) -> Vec<Item> {
    // Lowercasing ASCII keeps every byte offset, so the same positions index both strings.
    let lower = text.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut open: Vec<Option<String>> = Vec::new();
    let mut named: Option<String> = None;
    let mut at = 0;
    while let Some(found) = lower[at..].find('<') {
        let start = at + found;
        let Some(length) = lower[start..].find('>') else { break };
        let end = start + length;
        let tag = &lower[start + 1..end];
        at = end + 1;
        let is = |name: &str| tag == name || tag.starts_with(&format!("{name} "));
        if is("h3") {
            let close = lower[at..].find("</h3").map_or(text.len(), |i| at + i);
            named = Some(unescape(text[at..close].trim()));
            at = close;
        } else if is("dl") {
            open.push(named.take());
        } else if tag.starts_with("/dl") {
            open.pop();
        } else if is("a") {
            let close = lower[at..].find("</a").map_or(text.len(), |i| at + i);
            if let Some(url) = attribute(&text[start + 1..end], "href") {
                let folder = open.iter().flatten().fold(String::new(), |all, name| join(&all, name));
                out.push((folder, unescape(&strip_tags(&text[at..close])), unescape(&url)));
            }
            at = close;
        }
    }
    out
}
/// The value of an attribute inside one tag, found without regard to case.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let start = lower.find(&format!(" {name}="))? + name.len() + 2;
    let rest = &tag[start..];
    match rest.chars().next()? {
        quote @ ('"' | '\'') => rest[1..].find(quote).map(|i| rest[1..1 + i].to_owned()),
        _ => Some(rest.split_whitespace().next()?.to_owned()),
    }
}
fn strip_tags(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in text.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out
}
fn unescape(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}

#[cfg(test)]
fn row(folder: &str, title: &str, url: &str) -> Item {
    (folder.to_owned(), title.to_owned(), url.to_owned())
}
#[test]
fn safari_plist_keeps_folders_and_skips_the_reading_list() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Children</key><array>
 <dict><key>Title</key><string>BookmarksBar</string><key>WebBookmarkType</key><string>WebBookmarkTypeList</string>
  <key>Children</key><array>
   <dict><key>WebBookmarkType</key><string>WebBookmarkTypeLeaf</string><key>URLString</key><string>https://a.example/</string>
    <key>URIDictionary</key><dict><key>title</key><string>Alpha</string></dict></dict>
   <dict><key>Title</key><string>Work</string><key>WebBookmarkType</key><string>WebBookmarkTypeList</string>
    <key>Children</key><array>
     <dict><key>WebBookmarkType</key><string>WebBookmarkTypeLeaf</string><key>URLString</key><string>http://b.example/x</string>
      <key>URIDictionary</key><dict><key>title</key><string>Beta</string></dict></dict>
     <dict><key>WebBookmarkType</key><string>WebBookmarkTypeLeaf</string><key>URLString</key><string>javascript:alert(1)</string>
      <key>URIDictionary</key><dict><key>title</key><string>Script</string></dict></dict>
    </array></dict>
  </array></dict>
 <dict><key>Title</key><string>com.apple.ReadingList</string><key>WebBookmarkType</key><string>WebBookmarkTypeList</string>
  <key>Children</key><array>
   <dict><key>WebBookmarkType</key><string>WebBookmarkTypeLeaf</string><key>URLString</key><string>https://later.example/</string>
    <key>URIDictionary</key><dict><key>title</key><string>Later</string></dict></dict>
  </array></dict>
</array><key>WebBookmarkType</key><string>WebBookmarkTypeList</string></dict></plist>"#;
    let expected = vec![row("Favorites", "Alpha", "https://a.example/"), row("Favorites / Work", "Beta", "http://b.example/x")];
    assert_eq!(parse(xml.as_bytes()), expected);
    // The binary form carries the same tree.
    let tree = plist::Value::from_reader(std::io::Cursor::new(xml.as_bytes())).unwrap();
    let mut binary = Vec::new();
    plist::to_writer_binary(&mut binary, &tree).unwrap();
    assert!(binary.starts_with(b"bplist"));
    assert_eq!(parse(&binary), expected);
}
#[test]
fn chrome_json_walks_every_root() {
    let json = r#"{"checksum":"x","roots":{
      "bookmark_bar":{"type":"folder","name":"Bookmarks bar","children":[
        {"type":"url","name":"Alpha","url":"https://a.example/"},
        {"type":"folder","name":"News","children":[{"type":"url","name":"Beta","url":"https://b.example/"}]}]},
      "other":{"type":"folder","name":"Other bookmarks","children":[
        {"type":"url","name":"Alpha again","url":"https://a.example/"},
        {"type":"url","name":"File","url":"file:///etc/passwd"}]},
      "synced":{"type":"folder","name":"Mobile bookmarks","children":[{"type":"url","name":"","url":"https://m.example/"}]}},"version":1}"#;
    assert_eq!(
        parse(json.as_bytes()),
        vec![
            row("Bookmarks bar", "Alpha", "https://a.example/"),
            row("Bookmarks bar / News", "Beta", "https://b.example/"),
            row("Mobile bookmarks", "https://m.example/", "https://m.example/"),
        ]
    );
}
#[test]
fn netscape_html_nests_folders() {
    let page = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">
<H1>Bookmarks</H1>
<DL><p>
    <DT><H3 ADD_DATE="1" PERSONAL_TOOLBAR_FOLDER="true">Toolbar</H3>
    <DL><p>
        <DT><A HREF="https://a.example/?q=1&amp;r=2" ADD_DATE="2">Tom &amp; <b>Alpha</b></A>
        <DT><H3>Deep</H3>
        <DL><p>
            <DT><A HREF='https://b.example/' ICON_URI="data:x">Beta</A>
        </DL><p>
        <DT><a href="ftp://c.example/">Ftp</a>
    </DL><p>
    <DT><A HREF="https://top.example/">Top</A>
</DL><p>"#;
    assert_eq!(
        parse(page.as_bytes()),
        vec![
            row("Toolbar", "Tom & Alpha", "https://a.example/?q=1&r=2"),
            row("Toolbar / Deep", "Beta", "https://b.example/"),
            row("", "Top", "https://top.example/"),
        ]
    );
    assert!(parse(b"not a bookmarks file").is_empty());
    assert!(parse(b"{broken").is_empty());
}
