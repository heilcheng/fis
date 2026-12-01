//! Agent mode: AI agents use fis, in the open, in a profile of their own.
//!
//! Off by default. Turned on in Settings, fis listens on 127.0.0.1 only, and every
//! connection must first send the token shown in Settings, so neither a web page nor
//! another account on the Mac can drive it. An agent sees and controls only the tabs
//! of the Agent profile, which has its own cookies and logins: sign in to mail there
//! once and the agent can read it, while Personal, Work and private tabs stay out of
//! reach. Every action brings the agent's tab to the front, so you watch it work, and
//! fis writes what it is doing in the sidebar. Scripts of the agent's own run only on
//! local development servers (localhost), which is what coding agents need when they
//! build a web app.
//!
//! The protocol is one JSON object per line. scripts/fis-mcp.py, shipped inside the
//! app, turns it into an MCP server for Claude Code, Codex, Antigravity and local
//! agent harnesses.
use super::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::collections::VecDeque;
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::Duration;

pub const PORT: u16 = 47836;
const TOKEN_KEY: &str = "agent-token";
const PROFILE_NAME: &str = "Agent";
const WORLD: &str = "fis-agent";
static LISTENING: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicU64 = AtomicU64::new(0);
static TOKEN: Mutex<String> = Mutex::new(String::new());
/// Tasks you give from fis (File > Ask an Agent), waiting for an agent to take them.
static TASKS: Mutex<VecDeque<(u64, String)>> = Mutex::new(VecDeque::new());
static TASK_READY: Condvar = Condvar::new();
static NEXT_TASK: AtomicU64 = AtomicU64::new(1);
/// Agents connected right now.
static CONNECTED: AtomicU64 = AtomicU64::new(0);
/// Which agent took each task, by the name its runner gave.
static AGENT_OF: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());
thread_local! {
    /// The agent's script world, held for the whole run: WebKit forgets a named world,
    /// and everything its scripts kept, once nothing holds it.
    static AGENT_WORLD: RefCell<Option<Retained<WKContentWorld>>> = const { RefCell::new(None) };
}
fn agent_world(m: MainThreadMarker) -> Retained<WKContentWorld> {
    AGENT_WORLD.with_borrow_mut(|w| w.get_or_insert_with(|| unsafe { WKContentWorld::worldWithName(&ns(WORLD), m) }).clone())
}

/// Read the page for an agent: its text, and every link, button and field numbered,
/// so the agent can say "click 12". The numbered elements are kept in this content
/// world, which the page's own scripts cannot see, and the page's markup is not touched.
const READ: &str = r#"(() => {
  const max = 20000;
  window.__fisScan = () => {
    const label = (el) => (el.getAttribute('aria-label') || el.innerText || el.value || el.placeholder || el.title || el.name || '').trim().replace(/\s+/g, ' ').slice(0, 120);
    const visible = (el) => { const r = el.getBoundingClientRect(); const s = getComputedStyle(el); return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none'; };
    const seen = [], items = [];
    for (const el of document.querySelectorAll('a[href], button, input, textarea, select, [role=button], [role=link], [role=tab], [role=menuitem], [contenteditable=true]')) {
      if (!visible(el) || items.length >= 400) continue;
      const role = el.getAttribute('role') || el.tagName.toLowerCase() + (el.type ? ':' + el.type : '');
      seen.push(el);
      const item = { n: seen.length - 1, role, label: el.type === 'password' ? 'password field' : label(el) };
      if (el.href) item.href = el.href;
      if ('value' in el && el.type !== 'password' && el.tagName !== 'BUTTON' && el.type !== 'submit') item.value = String(el.value).slice(0, 200);
      items.push(item);
    }
    return { seen, items };
  };
  const { seen, items } = window.__fisScan();
  window.__fisAgent = seen;
  window.__fisItems = items;
  const text = (document.body ? document.body.innerText : '').replace(/\n{3,}/g, '\n\n');
  return JSON.stringify({ url: location.href, title: document.title, text: text.slice(0, max), truncated: text.length > max, items });
})()"#;

fn act(body: &str) -> String {
    // Pages that draw themselves again (React and the like) replace elements after a
    // read. Then the same item is found again by its role and label.
    format!("(() => {{ let el = (window.__fisAgent || [])[N]; if ((!el || !el.isConnected) && window.__fisScan) {{ const was = (window.__fisItems || [])[N]; const now = window.__fisScan(); const same = now.items.find((i) => was && i.role === was.role && i.label === was.label); el = same ? now.seen[same.n] : null; }} if (!el || !el.isConnected) return 'gone: read the page again'; {body} }})()")
}

/// Whether a page is a local development server, where an agent may run scripts.
pub fn is_local(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://")) else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = if host.starts_with('[') { host.split(']').next().map(|h| format!("{h}]")).unwrap_or_default() } else { host.split(':').next().unwrap_or("").to_owned() };
    host == "localhost" || host == "127.0.0.1" || host == "[::1]" || host.ends_with(".localhost")
}

fn random_token() -> String {
    use std::io::Read;
    let mut bytes = [0u8; 32];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes)).is_err() {
        return String::new();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Same length and bytes, compared in constant time.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && !a.is_empty() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// The token agents must send, made once and kept until a new one is asked for.
pub fn token(db: &Connection) -> String {
    if let Some(t) = store::blob(db, TOKEN_KEY).and_then(|b| String::from_utf8(b).ok()).filter(|t| t.len() == 64) {
        return t;
    }
    let t = random_token();
    let _ = store::set_blob(db, TOKEN_KEY, t.as_bytes());
    t
}
pub fn new_token(db: &Connection) -> String {
    let t = random_token();
    let _ = store::set_blob(db, TOKEN_KEY, t.as_bytes());
    *TOKEN.lock().unwrap() = t.clone();
    t
}

/// Start or stop listening to match the setting.
pub fn sync(db: &Connection) {
    if settings::get().agents {
        *TOKEN.lock().unwrap() = token(db);
        if !LISTENING.swap(true, Ordering::SeqCst) {
            let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
            std::thread::spawn(move || listen(generation));
        }
    } else if LISTENING.swap(false, Ordering::SeqCst) {
        GENERATION.fetch_add(1, Ordering::SeqCst);
    }
}

fn listen(generation: u64) {
    let listener = match TcpListener::bind(("127.0.0.1", PORT)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Agent mode: {e}");
            LISTENING.store(false, Ordering::SeqCst);
            let why = format!("Agent mode could not start: port {PORT} is in use");
            dispatch2::DispatchQueue::main().exec_async(move || with_app(|c| c.ui().notice.setStringValue(&ns(&why))));
            return;
        }
    };
    let _ = listener.set_nonblocking(true);
    while GENERATION.load(Ordering::SeqCst) == generation {
        match listener.accept() {
            Ok((stream, peer)) if peer.ip().is_loopback() => {
                let _ = stream.set_nonblocking(false);
                std::thread::spawn(move || serve(stream, generation));
            }
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

fn serve(stream: TcpStream, generation: u64) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(600)));
    let Ok(mut out) = stream.try_clone() else { return };
    let mut lines = BufReader::new(stream).lines();
    // The first line is the token. Anything else, such as a web page posting to this
    // port, is dropped without an answer.
    let Some(Ok(first)) = lines.next() else { return };
    let expected = TOKEN.lock().unwrap().clone();
    let given = first.trim().strip_prefix("FIS-AGENT ").unwrap_or("");
    if !same(given, &expected) {
        return;
    }
    let _ = writeln!(out, "{}", json!({ "ok": true, "fis": env!("CARGO_PKG_VERSION") }));
    CONNECTED.fetch_add(1, Ordering::SeqCst);
    dispatch2::DispatchQueue::main().exec_async(|| with_app(|c| c.ui().notice.setStringValue(&ns("An agent connected"))));
    for line in lines {
        if GENERATION.load(Ordering::SeqCst) != generation {
            break;
        }
        let Ok(line) = line else { break };
        let request: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                let _ = writeln!(out, "{}", json!({ "error": format!("not JSON: {e}") }));
                continue;
            }
        };
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        // Waiting for a task happens here, off the main thread, for up to 50 seconds.
        if request.get("method").and_then(Value::as_str) == Some("wait_task") {
            let agent: String = request.pointer("/params/agent").and_then(Value::as_str).unwrap_or("The agent").chars().take(40).collect();
            let mut answer = take_task(Duration::from_secs(50), generation, &agent);
            answer["id"] = id;
            if writeln!(out, "{answer}").is_err() {
                break;
            }
            continue;
        }
        let (tx, rx) = mpsc::channel::<Value>();
        dispatch2::DispatchQueue::main().exec_async(move || match front() {
            Some(c) => c.agent_call(&request, tx),
            None => {
                let _ = tx.send(json!({ "error": "fis has no window open" }));
            }
        });
        let answer = rx.recv_timeout(Duration::from_secs(45)).unwrap_or_else(|_| json!({ "error": "timed out" }));
        let mut answer = answer;
        answer["id"] = id;
        if writeln!(out, "{answer}").is_err() {
            break;
        }
    }
    CONNECTED.fetch_sub(1, Ordering::SeqCst);
    dispatch2::DispatchQueue::main().exec_async(|| with_app(|c| c.ui().notice.setStringValue(&ns("The agent disconnected"))));
}

/// Hand the oldest waiting task to an agent, or say there is none yet.
fn take_task(wait: Duration, generation: u64, agent: &str) -> Value {
    let mut queue = TASKS.lock().unwrap();
    let until = std::time::Instant::now() + wait;
    loop {
        if let Some((task, text)) = queue.pop_front() {
            let short: String = text.chars().take(60).collect();
            let who = agent.to_owned();
            AGENT_OF.lock().unwrap().push((task, who.clone()));
            dispatch2::DispatchQueue::main().exec_async(move || with_app(|c| c.ui().notice.setStringValue(&ns(&format!("{who}: working on \u{201c}{short}\u{201d}")))));
            return json!({ "task": task, "text": text });
        }
        let left = until.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() || GENERATION.load(Ordering::SeqCst) != generation {
            return json!({ "task": null });
        }
        queue = TASK_READY.wait_timeout(queue, left.min(Duration::from_secs(1))).unwrap().0;
    }
}

/// One reply, sent once even if a callback runs twice.
#[derive(Clone)]
struct Reply(Arc<Mutex<Option<mpsc::Sender<Value>>>>);
impl Reply {
    fn new(tx: mpsc::Sender<Value>) -> Self {
        Reply(Arc::new(Mutex::new(Some(tx))))
    }
    fn send(&self, v: Value) {
        if let Some(tx) = self.0.lock().unwrap().take() {
            let _ = tx.send(v);
        }
    }
    fn error(&self, why: &str) {
        self.send(json!({ "error": why }));
    }
}

thread_local! {
    /// What each task asked, to show beside its report.
    static ASKED: RefCell<HashMap<u64, String>> = RefCell::new(HashMap::new());
}

impl Controller {
    /// File > Ask an Agent: give a task to whichever agent is running for fis.
    pub fn ask_agent(&self) {
        if !settings::get().agents {
            return self.tell(
                "Agent mode is off",
                "Turn it on in Settings, Agents, and start an agent from there. It then takes the tasks you give here and works in fis's Agent tabs while you watch.",
            );
        }
        let Some(text) = self.ask_text(
            "Ask an agent",
            "Say what to do, as you would to a person: \u{201c}Compare the price of the Kindle Paperwhite on Amazon, Best Buy and Walmart.\u{201d} The agent works in the Agent profile, where you can watch it, and tells you what it found.",
            "",
        ) else {
            return;
        };
        let text = text.to_string().trim().to_owned();
        if text.is_empty() {
            return;
        }
        self.queue_task(text);
    }
    /// Put a task in line for the next agent that asks for one.
    pub fn queue_task(&self, text: String) {
        let task = NEXT_TASK.fetch_add(1, Ordering::SeqCst);
        ASKED.with_borrow_mut(|a| a.insert(task, text.clone()));
        TASKS.lock().unwrap().push_back((task, text));
        TASK_READY.notify_all();
        let waiting = if CONNECTED.load(Ordering::SeqCst) > 0 { "Given to the agent" } else { "Waiting for an agent: start one from Settings, Agents" };
        self.ui().notice.setStringValue(&ns(waiting));
    }

    /// Keep a report in the vault, in "fis/Agents", when a notes folder is chosen.
    fn agent_note(&self, task: u64, who: &str, asked: &str, text: &str) -> bool {
        if !self.has_vault() || text.is_empty() {
            return false;
        }
        let date: String = self.ui().db.query_row("SELECT date('now','localtime')", [], |r| r.get(0)).unwrap_or_default();
        let title: String = if asked.is_empty() { format!("Task {task}") } else { asked.chars().take(80).collect() };
        let quoted = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " "));
        let note = format!(
            "---\nsource: \"fis-task:{date}-{task}\"\nagent: {}\nasked: {}\nsaved: {date}\ntags: [fis, agent]\n---\n\n# {title}\n\nAsked of {who} in fis on {date}.\n\n{}\n",
            quoted(who),
            quoted(asked),
            text.trim()
        );
        self.put_note_in("Agents", &title, &format!("fis-task:{date}-{task}"), Some(note));
        true
    }

    fn agent_show_report(&self, asked: &str, text: &str) {
        let m = self.mtm();
        let alert = NSAlert::new(m);
        alert.setMessageText(&ns("The agent finished"));
        alert.setInformativeText(&ns(if asked.is_empty() { "Its report:" } else { asked }));
        let scroll = NSTextView::scrollableTextView(m);
        scroll.setFrame(rect(0., 0., 440., 240.));
        if let Some(page) = scroll.documentView().and_then(|d| d.downcast::<NSTextView>().ok()) {
            page.setString(&ns(if text.is_empty() { "(no report)" } else { text }));
            page.setEditable(false);
            page.setFont(Some(&NSFont::systemFontOfSize_weight(12.5, ui::REGULAR)));
        }
        alert.setAccessoryView(Some(&scroll));
        alert.addButtonWithTitle(&ns("Done"));
        alert.addButtonWithTitle(&ns("Copy"));
        if alert.runModal() == NSAlertSecondButtonReturn {
            let board = NSPasteboard::generalPasteboard();
            board.clearContents();
            board.setString_forType(&ns(text), unsafe { NSPasteboardTypeString });
        }
    }

    /// The Agent profile, made the first time an agent needs it.
    fn agent_profile(&self) -> String {
        let db = &self.ui().db;
        if let Some((id, _)) = store::profiles(db).unwrap_or_default().into_iter().find(|(_, n)| n == PROFILE_NAME) {
            return id;
        }
        let id = NSUUID::UUID().UUIDString().to_string();
        if store::add_profile(db, &id, PROFILE_NAME).is_ok() {
            for c in windows() {
                c.refresh();
            }
        }
        id
    }

    fn agent_tabs(&self, profile: &str) -> Vec<(i64, String, String)> {
        let ui = self.ui();
        let Ok(mut q) = ui.db.prepare("SELECT id, url, title FROM tabs WHERE profile=? AND window=? ORDER BY rank") else { return Vec::new() };
        q.query_map(rusqlite::params![profile, ui.number], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map(|rows| rows.flatten().collect()).unwrap_or_default()
    }

    /// Bring one of the agent's tabs to the front and hand back its page.
    fn agent_view(&self, params: &Value, profile: &str) -> Result<(i64, Retained<WKWebView>), String> {
        let tabs = self.agent_tabs(profile);
        let id = match params.get("tab").and_then(Value::as_i64) {
            Some(id) => id,
            None => tabs.last().map(|t| t.0).ok_or("no agent tabs: open one first")?,
        };
        if !tabs.iter().any(|t| t.0 == id) {
            return Err(format!("tab {id} is not one of the agent's tabs"));
        }
        self.show(id);
        let view = self.ui().views.borrow().get(&id).cloned().ok_or("the tab has no page")?;
        Ok((id, view))
    }

    fn agent_say(&self, what: &str) {
        self.ui().notice.setStringValue(&ns(&format!("Agent: {what}")));
    }

    /// Run `then` once the page has stopped loading, or after 15 seconds.
    fn agent_when_loaded(&self, view: Retained<WKWebView>, then: impl Fn(&WKWebView) + 'static) {
        let then = std::rc::Rc::new(then);
        let tries = std::rc::Rc::new(Cell::new(0));
        let check = RcBlock::new(move |timer: std::ptr::NonNull<NSTimer>| {
            tries.set(tries.get() + 1);
            // A tab brought back from sleep starts loading a moment after it shows, so
            // the first half second never counts as loaded.
            let blank = unsafe { view.URL() }.and_then(|u| u.absoluteString()).is_none_or(|u| u.to_string() == store::BLANK);
            if (tries.get() > 2 && !blank && !unsafe { view.isLoading() }) || tries.get() > 60 {
                unsafe { timer.as_ref().invalidate() };
                then(&view);
            }
        });
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.25, true, &check) };
    }

    fn agent_eval(&self, view: &WKWebView, code: &str, page_world: bool, reply: Reply, wrap: impl Fn(String) -> Value + 'static) {
        let done = RcBlock::new(move |value: *mut AnyObject, error: *mut NSError| {
            if let Some(e) = unsafe { error.as_ref() } {
                return reply.error(&e.localizedDescription().to_string());
            }
            let text = unsafe { value.as_ref() }
                .map(|v| match v.downcast_ref::<NSString>() {
                    Some(s) => s.to_string(),
                    None => match v.downcast_ref::<NSNumber>() {
                        Some(n) => n.stringValue().to_string(),
                        None => String::new(),
                    },
                })
                .unwrap_or_default();
            reply.send(wrap(text));
        });
        unsafe {
            if page_world {
                view.evaluateJavaScript_completionHandler(&ns(code), Some(&done));
            } else {
                view.evaluateJavaScript_inFrame_inContentWorld_completionHandler(&ns(code), None, &agent_world(self.mtm()), Some(&done));
            }
        }
    }

    pub fn agent_call(&self, request: &Value, tx: mpsc::Sender<Value>) {
        let reply = Reply::new(tx);
        if !settings::get().agents {
            return reply.error("agent mode is off in fis Settings");
        }
        let method = request.get("method").and_then(Value::as_str).unwrap_or("");
        let params = request.get("params").cloned().unwrap_or(json!({}));
        let profile = self.agent_profile();
        let ui = self.ui();
        match method {
            "tabs" => {
                let active = ui.active.get();
                let list: Vec<Value> = self.agent_tabs(&profile).into_iter().map(|(id, url, title)| json!({ "tab": id, "url": url, "title": title, "front": id == active })).collect();
                reply.send(json!({ "tabs": list }));
            }
            "open" => {
                let url = params.get("url").and_then(Value::as_str).unwrap_or("");
                if !(url.starts_with("https://") || url.starts_with("http://")) {
                    return reply.error("open takes an http or https address");
                }
                match store::add_in(&ui.db, ui.number, &profile, url) {
                    Ok(id) => {
                        self.refresh();
                        self.show(id);
                        self.agent_say(&format!("opened {}", host_of(url)));
                        reply.send(json!({ "tab": id }));
                    }
                    Err(e) => reply.error(&e.to_string()),
                }
            }
            "goto" => {
                let url = params.get("url").and_then(Value::as_str).unwrap_or("").to_owned();
                if !(url.starts_with("https://") || url.starts_with("http://")) {
                    return reply.error("goto takes an http or https address");
                }
                match self.agent_view(&params, &profile) {
                    Ok((id, view)) => {
                        if let Some(u) = NSURL::URLWithString(&ns(&url)) {
                            unsafe { view.loadRequest(&NSURLRequest::requestWithURL(&u)) };
                        }
                        self.agent_say(&format!("going to {}", host_of(&url)));
                        reply.send(json!({ "tab": id }));
                    }
                    Err(e) => reply.error(&e),
                }
            }
            "read" => match self.agent_view(&params, &profile) {
                Ok((_, view)) => {
                    self.agent_say("reading the page");
                    let this = self.retain();
                    self.agent_when_loaded(view, move |v| {
                        let reply = reply.clone();
                        this.agent_eval(v, READ, false, reply, |text| serde_json::from_str(&text).unwrap_or(json!({ "text": text })));
                    });
                }
                Err(e) => reply.error(&e),
            },
            "click" | "type" => {
                let Some(n) = params.get("n").and_then(Value::as_u64) else { return reply.error("give the number of an item from read") };
                match self.agent_view(&params, &profile) {
                    Ok((_, view)) => {
                        let body = if method == "click" {
                            self.agent_say(&format!("clicking item {n}"));
                            "el.scrollIntoView({block: 'center'}); el.click(); return 'clicked';".to_owned()
                        } else {
                            let text = params.get("text").and_then(Value::as_str).unwrap_or("");
                            let submit = params.get("submit").and_then(Value::as_bool).unwrap_or(false);
                            self.agent_say(&format!("typing into item {n}"));
                            format!(
                                "el.focus(); const v = {text}; const p = Object.getPrototypeOf(el); const d = Object.getOwnPropertyDescriptor(p, 'value'); if (d && d.set) d.set.call(el, v); else if (el.isContentEditable) el.textContent = v; else el.value = v; el.dispatchEvent(new Event('input', {{bubbles: true}})); el.dispatchEvent(new Event('change', {{bubbles: true}})); if ({submit}) {{ const f = el.form; if (f && f.requestSubmit) f.requestSubmit(); else el.dispatchEvent(new KeyboardEvent('keydown', {{key: 'Enter', bubbles: true}})); }} return 'typed';",
                                text = serde_json::to_string(text).unwrap_or_default()
                            )
                        };
                        let code = act(&body).replace("[N]", &format!("[{n}]"));
                        self.agent_eval(&view, &code, false, reply, |t| json!({ "result": t }));
                    }
                    Err(e) => reply.error(&e),
                }
            }
            "scroll" => match self.agent_view(&params, &profile) {
                Ok((_, view)) => {
                    let by = params.get("by").and_then(Value::as_f64).unwrap_or(600.);
                    self.agent_eval(&view, &format!("window.scrollBy(0, {by}); String(Math.round(scrollY))"), false, reply, |t| json!({ "scrollY": t }));
                }
                Err(e) => reply.error(&e),
            },
            "back" => match self.agent_view(&params, &profile) {
                Ok((id, view)) => {
                    unsafe { view.goBack() };
                    reply.send(json!({ "tab": id }));
                }
                Err(e) => reply.error(&e),
            },
            "close" => match self.agent_view(&params, &profile) {
                Ok((id, _)) => {
                    self.close(id);
                    reply.send(json!({ "closed": id }));
                }
                Err(e) => reply.error(&e),
            },
            "snapshot" => match self.agent_view(&params, &profile) {
                Ok((_, view)) => {
                    let this = self.retain();
                    self.agent_when_loaded(view, move |v| {
                        let reply = reply.clone();
                        let done = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
                            let Some(image) = (unsafe { image.as_ref() }) else {
                                return reply.error(&unsafe { error.as_ref() }.map(|e| e.localizedDescription().to_string()).unwrap_or_else(|| "no picture".into()));
                            };
                            let jpeg = image
                                .TIFFRepresentation()
                                .and_then(|tiff| NSBitmapImageRep::imageRepWithData(&tiff))
                                .and_then(|rep| unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::JPEG, &NSDictionary::new()) });
                            match jpeg {
                                Some(data) => reply.send(json!({ "jpeg": data.base64EncodedStringWithOptions(NSDataBase64EncodingOptions::empty()).to_string() })),
                                None => reply.error("the picture could not be made"),
                            }
                        });
                        let config = unsafe { WKSnapshotConfiguration::new(this.mtm()) };
                        unsafe { config.setSnapshotWidth(Some(&NSNumber::new_f64(v.bounds().size.width.min(1200.)))) };
                        unsafe { v.takeSnapshotWithConfiguration_completionHandler(Some(&config), &done) };
                    });
                }
                Err(e) => reply.error(&e),
            },
            "eval" => match self.agent_view(&params, &profile) {
                Ok((_, view)) => {
                    let url = unsafe { view.URL() }.and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default();
                    if !is_local(&url) {
                        return reply.error("scripts run only on local development servers such as http://localhost:3000");
                    }
                    let code = params.get("code").and_then(Value::as_str).unwrap_or("");
                    self.agent_say("running a script on the local page");
                    let wrapped = format!("(() => {{ try {{ const r = eval({}); return typeof r === 'string' ? r : JSON.stringify(r); }} catch (e) {{ return 'Error: ' + e.message; }} }})()", serde_json::to_string(code).unwrap_or_default());
                    self.agent_eval(&view, &wrapped, true, reply, |t| json!({ "result": t }));
                }
                Err(e) => reply.error(&e),
            },
            "report" => {
                let task = params.get("task").and_then(Value::as_u64).unwrap_or(0);
                let text = params.get("text").and_then(Value::as_str).unwrap_or("").trim().to_owned();
                let asked = ASKED.with_borrow_mut(|a| a.remove(&task)).unwrap_or_default();
                let who = {
                    let mut all = AGENT_OF.lock().unwrap();
                    let at = all.iter().position(|(t, _)| *t == task);
                    at.map(|i| all.remove(i).1).unwrap_or_else(|| "The agent".into())
                };
                let saved = self.agent_note(task, &who, &asked, &text);
                reply.send(json!({ "shown": true, "saved_to_vault": saved }));
                self.ui().notice.setStringValue(&ns(&format!("{who} finished{}", if saved { ", and the report is in your vault" } else { "" })));
                let this = self.retain();
                // Shown after this answer is on its way, so the agent is not kept waiting.
                let show = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| this.agent_show_report(&asked, &text));
                unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.05, false, &show) };
            }
            _ => reply.error("unknown method; use tabs, open, goto, read, click, type, scroll, back, close, snapshot, eval, wait_task or report"),
        }
    }
}

#[test]
fn agents_stay_local() {
    assert!(is_local("http://localhost:3000/app"));
    assert!(is_local("http://127.0.0.1:5173"));
    assert!(is_local("http://[::1]:8080/"));
    assert!(is_local("http://my-app.localhost/"));
    assert!(!is_local("https://localhost.evil.example/"));
    assert!(!is_local("https://mail.google.com/"));
    assert!(same("abc", "abc") && !same("abc", "abd") && !same("", ""));
    assert_eq!(random_token().len(), 64);
}

impl Controller {
    /// Copy a setup for an agent: 0 Claude Code, 1 Codex, 2 MCP JSON for anything else;
    /// 3, 4 and 5 copy the runner that hands your tasks to Claude Code, Codex or any agent.
    pub fn agent_copy(&self, kind: usize) {
        let token = token(&self.ui().db);
        let resources = NSBundle::mainBundle().resourcePath().map(|p| p.to_string()).unwrap_or_else(|| "/Applications/fis.app/Contents/Resources".into());
        let bridge = format!("{resources}/fis-mcp.py");
        let runner = format!("{resources}/fis-agent-runner.py");
        let text = match kind {
            0 => format!("claude mcp add fis --env FIS_AGENT_TOKEN={token} -- python3 \"{bridge}\""),
            1 => format!("codex mcp add fis --env FIS_AGENT_TOKEN={token} -- python3 \"{bridge}\""),
            3 => format!("FIS_AGENT_TOKEN={token} python3 \"{runner}\" -- claude -p --allowedTools mcp__fis"),
            4 => format!("FIS_AGENT_TOKEN={token} python3 \"{runner}\" -- codex exec --full-auto"),
            5 => format!("FIS_AGENT_TOKEN={token} python3 \"{runner}\" -- <your agent command, which takes the task as its last argument>"),
            _ => serde_json::to_string_pretty(&json!({ "mcpServers": { "fis": { "command": "python3", "args": [bridge], "env": { "FIS_AGENT_TOKEN": token } } } })).unwrap_or_default(),
        };
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        board.setString_forType(&ns(&text), unsafe { NSPasteboardTypeString });
        self.ui().notice.setStringValue(&ns(if kind >= 3 { "Copied the runner command, with your token" } else { "Copied the agent setup, with your token" }));
    }
}
