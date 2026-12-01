//! User settings, kept in the session database and mirrored in memory for fast reads.
use rusqlite::{Connection, Result, params};
use std::cell::RefCell;

/// Search engines: name and the address a query is appended to.
pub const ENGINES: [(&str, &str); 5] = [
    ("DuckDuckGo", "https://duckduckgo.com/?q="),
    ("Google", "https://www.google.com/search?q="),
    ("Brave Search", "https://search.brave.com/search?q="),
    ("Kagi", "https://kagi.com/search?q="),
    ("Bing", "https://www.bing.com/search?q="),
];
/// Developer user-agent overrides. An empty string keeps fis's own Safari identity.
pub const AGENTS: [(&str, &str); 3] = [
    ("fis (Safari)", ""),
    ("Chrome (compatibility only)", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36"),
    ("Firefox (compatibility only)", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:144.0) Gecko/20100101 Firefox/144.0"),
];
/// Idle time before a background tab is put to sleep, in minutes. Zero is never.
pub const SLEEP: [(&str, u64); 4] = [("Never", 0), ("After 15 minutes", 15), ("After 30 minutes", 30), ("After 1 hour", 60)];
/// How many background tabs stay awake; older ones sleep and wake where they were.
pub const AWAKE: [(&str, usize); 4] = [("All of them", 0), ("The 6 most recent", 6), ("The 4 most recent", 4), ("The 2 most recent", 2)];
/// Seconds a background tab beyond the awake few stays out of sight before it sleeps.
pub const AWAKE_GRACE: u64 = 10;

/// What hidden tabs may do. Index into this list is the stored value.
pub const BACKGROUND: [&str; 3] = ["Run normally", "Throttle timers", "Suspend"];

/// Privacy modes. Choosing one sets the individual switches listed in `preset`.
/// What a launch opens. Index is the stored value.
pub const STARTUP: [&str; 2] = ["Reopen last session\u{2019}s tabs", "Start with a new tab (pinned tabs stay)"];
/// Page zoom for sites that have no zoom of their own.
pub const ZOOMS: [(&str, f64); 6] = [("75%", 0.75), ("85%", 0.85), ("100%", 1.0), ("115%", 1.15), ("125%", 1.25), ("150%", 1.5)];
/// The smallest text size a page may use.
pub const FONTS: [(&str, f64); 5] = [("No minimum", 0.), ("9 points", 9.), ("12 points", 12.), ("14 points", 14.), ("18 points", 18.)];
/// Window colours. Index is the stored value.
pub const LOOKS: [&str; 3] = ["Dark", "Light", "Match the system"];
pub const MODES: [&str; 3] = ["Relaxed", "Balanced", "Private"];
/// The switches each mode sets: (setting, value).
pub fn preset(mode: usize) -> [(&'static str, i64); 6] {
    match mode {
        // Fewest broken sites: no blocking, no link cleaning, no hardening.
        0 => [("gpc", 0), ("block", 0), ("strip", 0), ("https", 1), ("lockdown", 0), ("strict", 0)],
        // Everything on. Lockdown Mode stays a separate switch: it removes WebGL and
        // audio, which leaves too little to randomise and is itself a rare setup.
        2 => [("gpc", 1), ("block", 1), ("strip", 1), ("https", 1), ("lockdown", 1), ("strict", 0)],
        _ => [("gpc", 1), ("block", 1), ("strip", 1), ("https", 1), ("lockdown", 1), ("strict", 0)],
    }
}
/// What happens to stored data when fis quits. Index is the stored value.
pub const ON_QUIT: [&str; 3] = ["Keep everything", "Clear history", "Clear history and website data"];
/// Reading mode: text sizes in pixels, themes and column widths in em.
pub const READER_SIZES: [u32; 7] = [15, 17, 19, 21, 23, 26, 30];
pub const READER_THEMES: [&str; 3] = ["paper", "sepia", "night"];
pub const READER_WIDTHS: [u32; 3] = [30, 36, 46];
/// What a new tab shows behind the search field.
pub const SCENES: [&str; 3] = ["Pond", "Sharks (uses more CPU)", "Nothing"];

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub scene: usize,
    /// Send the Global Privacy Control signal.
    pub gpc: bool,
    pub quit: usize,
    pub mode: usize,
    /// Lockdown Mode in every tab, not only private ones.
    pub strict: bool,
    pub background: usize,
    pub lockdown: bool,
    pub search: usize,
    pub animate: bool,
    pub icons: bool,
    pub block: bool,
    pub strip: bool,
    pub https: bool,
    pub sleep: usize,
    pub inspector: bool,
    pub javascript: bool,
    pub agent: usize,
    pub look: usize,
    pub startup: usize,
    pub zoom: usize,
    pub font: usize,
    /// Show history and bookmark suggestions while typing an address.
    pub suggest: bool,
    /// Ask where to save each download instead of saving to Downloads.
    pub ask_save: bool,
    /// Reading mode text size (index), theme and column width.
    pub reader_size: usize,
    pub reader_theme: usize,
    pub reader_width: usize,
    /// Let AI agents use fis, in the Agent profile only.
    pub agents: bool,
    pub awake: usize,
    /// Let muted videos start on their own.
    pub autoplay: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { gpc: true, quit: 0, scene: 0, mode: 1, strict: false, background: 1, lockdown: true, search: 0, animate: true, icons: true, block: true, strip: true, https: true, sleep: 2, inspector: false, javascript: true, agent: 0, look: 0, startup: 0, zoom: 2, font: 0, suggest: true, ask_save: false, reader_size: 2, reader_theme: 0, reader_width: 1, agents: false, awake: 3, autoplay: false }
    }
}
impl Settings {
    fn apply(&mut self, key: &str, value: i64) {
        let on = value != 0;
        let index = |limit: usize| (value.max(0) as usize).min(limit - 1);
        match key {
            "search" => self.search = index(ENGINES.len()),
            "animate" => self.animate = on,
            "icons" => self.icons = on,
            "block" => self.block = on,
            "strip" => self.strip = on,
            "https" => self.https = on,
            "sleep" => self.sleep = index(SLEEP.len()),
            "inspector" => self.inspector = on,
            "javascript" => self.javascript = on,
            "agent" => self.agent = index(AGENTS.len()),
            "mode" => self.mode = index(MODES.len()),
            "strict" => self.strict = on,
            "gpc" => self.gpc = on,
            "quit" => self.quit = index(ON_QUIT.len()),
            "scene" => self.scene = index(SCENES.len()),
            "look" => self.look = index(LOOKS.len()),
            "startup" => self.startup = index(STARTUP.len()),
            "zoom" => self.zoom = index(ZOOMS.len()),
            "font" => self.font = index(FONTS.len()),
            "suggest" => self.suggest = on,
            "ask_save" => self.ask_save = on,
            "rsize" => self.reader_size = index(READER_SIZES.len()),
            "rtheme" => self.reader_theme = index(READER_THEMES.len()),
            "rwidth" => self.reader_width = index(READER_WIDTHS.len()),
            "background" => self.background = index(BACKGROUND.len()),
            "lockdown" => self.lockdown = on,
            "agents" => self.agents = on,
            "awake" => self.awake = index(AWAKE.len()),
            "autoplay" => self.autoplay = on,
            _ => {}
        }
    }
}
thread_local! {
    static CURRENT: RefCell<Settings> = RefCell::new(Settings::default());
}
pub fn get() -> Settings {
    CURRENT.with_borrow(Settings::clone)
}
pub fn load(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value INTEGER NOT NULL)")?;
    let rows: Vec<(String, i64)> = db
        .prepare("SELECT key,value FROM settings")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_>>()?;
    CURRENT.with_borrow_mut(|s| {
        *s = Settings::default();
        for (key, value) in rows {
            s.apply(&key, value);
        }
    });
    Ok(())
}
pub fn set(db: &Connection, key: &str, value: i64) -> Result<()> {
    CURRENT.with_borrow_mut(|s| s.apply(key, value));
    db.execute(
        "INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2",
        params![key, value],
    )?;
    Ok(())
}
/// Switch privacy mode: store it and every switch it implies.
/// For measurements run from the command line: a mode's page settings without the database.
pub fn force(mode: usize) {
    CURRENT.with_borrow_mut(|s| {
        s.mode = mode;
        s.lockdown = false;
        s.strict = false;
    });
}
pub fn choose_mode(db: &Connection, mode: usize) -> Result<()> {
    set(db, "mode", mode as i64)?;
    for (key, value) in preset(mode) {
        set(db, key, value)?;
    }
    Ok(())
}
#[test]
fn modes_set_their_switches() -> Result<()> {
    let db = Connection::open_in_memory()?;
    load(&db)?;
    choose_mode(&db, 2)?;
    let s = get();
    assert!(s.block && s.strip && s.lockdown && !s.strict && s.gpc && s.icons && s.mode == 2);
    choose_mode(&db, 0)?;
    let s = get();
    assert!(!s.block && !s.strip && !s.lockdown && !s.strict && !s.gpc && s.icons && s.https);
    choose_mode(&db, 1)?;
    assert!(get().block && !get().strict);
    CURRENT.with_borrow_mut(|s| *s = Settings::default());
    Ok(())
}
#[test]
fn settings_round_trip_and_clamp() -> Result<()> {
    let db = Connection::open_in_memory()?;
    load(&db)?;
    assert_eq!(get(), Settings::default());
    assert_eq!(SLEEP[get().sleep].1, 30, "background tabs sleep after half an hour unless told otherwise");
    set(&db, "search", 99)?;
    set(&db, "block", 0)?;
    set(&db, "sleep", 2)?;
    load(&db)?;
    let s = get();
    assert_eq!(s.search, ENGINES.len() - 1);
    assert!(!s.block && s.strip);
    assert_eq!(SLEEP[s.sleep].1, 30);
    CURRENT.with_borrow_mut(|s| *s = Settings::default());
    Ok(())
}
#[test]
fn new_settings_have_safe_defaults_and_bounds() -> Result<()> {
    let db = Connection::open_in_memory()?;
    load(&db)?;
    let s = get();
    assert_eq!((s.startup, ZOOMS[s.zoom].1, FONTS[s.font].1, s.suggest, s.ask_save), (0, 1.0, 0., true, false));
    set(&db, "zoom", 99)?;
    assert_eq!(get().zoom, ZOOMS.len() - 1, "out-of-range values are clamped");
    CURRENT.with_borrow_mut(|s| *s = Settings::default());
    Ok(())
}
#[test]
fn reader_settings_default_and_clamp() -> Result<()> {
    let db = Connection::open_in_memory()?;
    load(&db)?;
    let s = get();
    assert_eq!((s.reader_size, s.reader_theme, s.reader_width), (2, 0, 1));
    set(&db, "rsize", 99)?;
    set(&db, "rtheme", 2)?;
    set(&db, "rwidth", -4)?;
    load(&db)?;
    let s = get();
    assert_eq!((s.reader_size, s.reader_theme, s.reader_width), (READER_SIZES.len() - 1, 2, 0));
    CURRENT.with_borrow_mut(|s| *s = Settings::default());
    Ok(())
}
