use rusqlite::{Connection, Result, params};

pub const PERSONAL: &str = "5CC41CD3-A514-470D-803A-178601B2B491";
pub const WORK: &str = "D0258452-2F1B-4E62-831B-322C61FF570E";
/// Favourites a new installation starts with.
pub const STARTERS: [(&str, &str); 8] = [
    ("Hacker News", "https://news.ycombinator.com/"),
    ("X", "https://x.com/"),
    ("ChatGPT", "https://chatgpt.com/"),
    ("GitHub", "https://github.com/"),
    ("YouTube", "https://www.youtube.com/"),
    ("Gmail", "https://mail.google.com/"),
    ("Wikipedia", "https://www.wikipedia.org/"),
    ("Reddit", "https://www.reddit.com/"),
];
pub const BLANK: &str = "about:blank";
/// Tabs in this profile use a throwaway website store and are never written to disk.
pub const PRIVATE: &str = "private";

#[derive(Debug)]
pub struct Tab {
    pub id: i64,
    /// Pinned tabs stay at the top of their group and are never put to sleep.
    pub pinned: bool,
    pub profile: String,
    pub url: String,
    pub title: String,
    /// The browser window the tab sits in. Windows are numbered from 1.
    pub window: i64,
}

pub fn initialize(db: &Connection) -> Result<()> {
    // Deleted rows are overwritten, so cleared history does not linger in the file.
    db.execute_batch("PRAGMA secure_delete=ON;")?;
    db.execute_batch("PRAGMA journal_mode=WAL;
        CREATE TABLE IF NOT EXISTS tabs(id INTEGER PRIMARY KEY, profile TEXT NOT NULL, url TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS history(url TEXT PRIMARY KEY, title TEXT NOT NULL, visits INTEGER NOT NULL, last INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS selection(singleton INTEGER PRIMARY KEY CHECK(singleton=1), tab INTEGER NOT NULL);")?;
    // Catalogs written by the first prototype have no page titles.
    if db.prepare("SELECT title FROM tabs LIMIT 1").is_err() {
        db.execute_batch("ALTER TABLE tabs ADD COLUMN title TEXT NOT NULL DEFAULT ''")?;
    }
    // Tabs gained an order of their own when they became movable.
    if db.prepare("SELECT rank FROM tabs LIMIT 1").is_err() {
        db.execute_batch("ALTER TABLE tabs ADD COLUMN rank REAL; UPDATE tabs SET rank=id;")?;
    }
    if db.prepare("SELECT pinned FROM tabs LIMIT 1").is_err() {
        db.execute_batch("ALTER TABLE tabs ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0")?;
    }
    // Sessions from before multiple windows put every tab in the first window.
    if db.prepare("SELECT window FROM tabs LIMIT 1").is_err() {
        db.execute_batch("ALTER TABLE tabs ADD COLUMN window INTEGER NOT NULL DEFAULT 1")?;
    }
    // Each window remembers its own selected tab. The old single selection becomes window 1's.
    if db.query_row("SELECT count(*) FROM sqlite_master WHERE name='chosen'", [], |r| r.get::<_, i64>(0))? == 0 {
        db.execute_batch("CREATE TABLE chosen(window INTEGER PRIMARY KEY, tab INTEGER NOT NULL);
            INSERT INTO chosen(window,tab) SELECT 1,tab FROM selection;")?;
    }
    db.execute_batch("CREATE TABLE IF NOT EXISTS zoom(host TEXT PRIMARY KEY, factor REAL NOT NULL);
        CREATE TABLE IF NOT EXISTS permissions(host TEXT NOT NULL, kind TEXT NOT NULL, allow INTEGER NOT NULL, PRIMARY KEY(host,kind));")?;
    // Answers saved before they were kept per origin were for a bare host; they meant https.
    db.execute("UPDATE OR REPLACE permissions SET host='https://'||host WHERE instr(host,'://')=0", [])?;
    // Favourites are seeded once, when the table is first created.
    let fresh = db.query_row("SELECT count(*) FROM sqlite_master WHERE name='pins'", [], |r| r.get::<_, i64>(0))? == 0;
    db.execute_batch("CREATE TABLE IF NOT EXISTS lists(id TEXT PRIMARY KEY, rules INTEGER NOT NULL, fetched INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS lists_off(id TEXT PRIMARY KEY);
        CREATE TABLE IF NOT EXISTS lists_seen(id TEXT PRIMARY KEY);
        CREATE TABLE IF NOT EXISTS custom_lists(url TEXT PRIMARY KEY);
        CREATE TABLE IF NOT EXISTS exceptions(host TEXT PRIMARY KEY);")?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS bookmarks(id INTEGER PRIMARY KEY, folder TEXT NOT NULL DEFAULT '', title TEXT NOT NULL, url TEXT NOT NULL, added INTEGER NOT NULL)")?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS pins(position INTEGER PRIMARY KEY, name TEXT NOT NULL, url TEXT NOT NULL)")?;
    init_highlights(db)?;
    if fresh {
        for (name, url) in STARTERS {
            add_pin(db, name, url)?;
        }
    }
    // Private tabs live in an in-memory table for this connection only.
    db.execute_batch("PRAGMA temp_store=MEMORY;
        CREATE TABLE IF NOT EXISTS extensions(path TEXT PRIMARY KEY);
        CREATE TEMP TABLE IF NOT EXISTS ptabs(id INTEGER PRIMARY KEY, profile TEXT NOT NULL, url TEXT NOT NULL, title TEXT NOT NULL DEFAULT '', window INTEGER NOT NULL DEFAULT 1);
        DROP VIEW IF EXISTS temp.all_tabs;
        CREATE TEMP VIEW all_tabs AS SELECT id,profile,url,title,rank,pinned,window FROM main.tabs UNION ALL SELECT id,profile,url,title,id,0,window FROM temp.ptabs;")?;
    db.execute("INSERT INTO tabs(profile,url) SELECT ?1,'about:blank' WHERE NOT EXISTS(SELECT 1 FROM tabs)", [PERSONAL])?;
    // Profiles: Personal and Work exist from the start, and the user can add more.
    db.execute_batch("CREATE TABLE IF NOT EXISTS profiles(id TEXT PRIMARY KEY, name TEXT NOT NULL, rank INTEGER NOT NULL);")?;
    db.execute("INSERT OR IGNORE INTO profiles(id,name,rank) VALUES(?1,'Personal',0),(?2,'Work',1)", [PERSONAL, WORK])?;
    profiles(db)?;
    Ok(())
}
thread_local! {
    /// Profile names by id, refreshed whenever the list is read.
    static NAMES: std::cell::RefCell<std::collections::HashMap<String, String>> = Default::default();
}
/// Every persistent profile, in sidebar order: (id, name).
pub fn profiles(db: &Connection) -> Result<Vec<(String, String)>> {
    let all: Vec<(String, String)> = db
        .prepare("SELECT id,name FROM profiles ORDER BY rank,rowid")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_>>()?;
    NAMES.with_borrow_mut(|names| {
        names.clear();
        names.extend(all.iter().cloned());
    });
    Ok(all)
}
pub fn profile_ids(db: &Connection) -> Vec<String> {
    profiles(db).map(|all| all.into_iter().map(|(id, _)| id).collect()).unwrap_or_else(|_| vec![PERSONAL.to_owned(), WORK.to_owned()])
}
/// A profile's name as last read, if it is a persistent profile.
pub fn profile_label(id: &str) -> Option<String> {
    NAMES.with_borrow(|names| names.get(id).cloned())
}
/// Add a profile under a new id (a UUID, which also names its website data store).
pub fn add_profile(db: &Connection, id: &str, name: &str) -> Result<()> {
    db.execute("INSERT INTO profiles(id,name,rank) SELECT ?1,?2,COALESCE(MAX(rank),0)+1 FROM profiles", params![id, name.trim()])?;
    profiles(db)?;
    Ok(())
}
pub fn rename_profile(db: &Connection, id: &str, name: &str) -> Result<()> {
    db.execute("UPDATE profiles SET name=?2 WHERE id=?1", params![id, name.trim()])?;
    profiles(db)?;
    Ok(())
}
/// Forget a profile and its saved tabs. Its website data is removed by the caller.
pub fn delete_profile(db: &Connection, id: &str) -> Result<()> {
    db.execute("DELETE FROM profiles WHERE id=?", [id])?;
    db.execute("DELETE FROM tabs WHERE profile=?", [id])?;
    profiles(db)?;
    Ok(())
}
#[test]
fn profiles_can_be_added_renamed_and_removed() -> Result<()> {
    let db = Connection::open_in_memory()?;
    initialize(&db)?;
    assert_eq!(profile_ids(&db), vec![PERSONAL.to_owned(), WORK.to_owned()]);
    let school = "0E0C9A2B-3C1D-4E5F-8A9B-0C1D2E3F4A5B";
    add_profile(&db, school, " School ")?;
    add_url(&db, school, "https://a.example/")?;
    assert_eq!(profile_label(school).as_deref(), Some("School"));
    rename_profile(&db, school, "Uni")?;
    assert_eq!(profiles(&db)?.last().cloned(), Some((school.to_owned(), "Uni".to_owned())));
    delete_profile(&db, school)?;
    assert!(tabs(&db)?.iter().all(|t| t.profile != school), "its tabs go with it");
    assert_eq!(profile_label(school), None);
    initialize(&db)?;
    assert_eq!(profile_ids(&db).len(), 2, "Personal and Work are not added twice");
    Ok(())
}
pub fn tabs(db: &Connection) -> Result<Vec<Tab>> {
    db.prepare("SELECT id,profile,url,title,pinned,window FROM all_tabs ORDER BY pinned DESC, abs(rank), abs(id)")?
        .query_map([], |r| {
            Ok(Tab {
                pinned: r.get::<_, i64>(4)? != 0,
                window: r.get(5)?,
                id: r.get(0)?,
                profile: r.get(1)?,
                url: r.get(2)?,
                title: r.get(3)?,
            })
        })?
        .collect()
}
/// Pin or unpin a saved tab. Private tabs cannot be pinned. Returns the new state.
pub fn toggle_pin(db: &Connection, id: i64) -> Result<bool> {
    db.execute("UPDATE tabs SET pinned = 1 - pinned WHERE id=?", [id])?;
    db.query_row("SELECT pinned FROM tabs WHERE id=?", [id], |r| r.get::<_, i64>(0)).map(|p| p != 0)
}
pub fn is_pinned(db: &Connection, id: i64) -> bool {
    db.query_row("SELECT pinned FROM tabs WHERE id=?", [id], |r| r.get::<_, i64>(0)).is_ok_and(|p| p != 0)
}
/// Put a saved tab at `index` within its group, counting from the top as the sidebar
/// shows it. Pinned tabs keep their place above the others.
pub fn place(db: &Connection, id: i64, index: usize) -> Result<()> {
    let (profile, window): (String, i64) = db.query_row("SELECT profile,window FROM tabs WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let mut order: Vec<i64> = db
        .prepare("SELECT id FROM tabs WHERE profile=?1 AND window=?2 ORDER BY pinned DESC, rank, id")?
        .query_map(params![profile, window], |r| r.get(0))?
        .collect::<Result<_>>()?;
    order.retain(|&other| other != id);
    order.insert(index.min(order.len()), id);
    let tx = db.unchecked_transaction()?;
    for (rank, tab) in order.iter().enumerate() {
        tx.execute("UPDATE tabs SET rank=?1 WHERE id=?2", params![rank as f64 + 1., tab])?;
    }
    tx.commit()
}
pub fn add(db: &Connection, profile: &str) -> Result<i64> {
    add_url(db, profile, BLANK)
}
/// The table that holds a tab. Private tabs have negative identifiers.
pub fn table(id: i64) -> &'static str {
    if id < 0 { "temp.ptabs" } else { "main.tabs" }
}
pub fn add_url(db: &Connection, profile: &str, url: &str) -> Result<i64> {
    add_in(db, 1, profile, url)
}
/// Add a tab to a given window.
pub fn add_in(db: &Connection, window: i64, profile: &str, url: &str) -> Result<i64> {
    if profile == PRIVATE {
        db.execute(
            "INSERT INTO temp.ptabs(id,profile,url,window) SELECT COALESCE(MIN(id),0)-1,?1,?2,?3 FROM temp.ptabs",
            params![profile, url, window],
        )?;
        return db.query_row("SELECT MIN(id) FROM temp.ptabs", [], |r| r.get(0));
    }
    db.execute(
        "INSERT INTO tabs(profile,url,window) VALUES(?1,?2,?3)",
        params![profile, url, window],
    )?;
    let id = db.last_insert_rowid();
    db.execute("UPDATE tabs SET rank=id WHERE id=?", [id])?;
    Ok(id)
}
/// The window a tab sits in.
pub fn window_of(db: &Connection, id: i64) -> Option<i64> {
    db.query_row("SELECT window FROM all_tabs WHERE id=?", [id], |r| r.get(0)).ok()
}
/// Move a tab to another window. It goes to the end of its group there.
pub fn set_window(db: &Connection, id: i64, window: i64) -> Result<()> {
    if id < 0 {
        db.execute("UPDATE temp.ptabs SET window=?1 WHERE id=?2", params![window, id])?;
    } else {
        db.execute(
            "UPDATE tabs SET window=?1, rank=(SELECT COALESCE(MAX(rank),0)+1 FROM tabs) WHERE id=?2",
            params![window, id],
        )?;
    }
    Ok(())
}
/// Windows that hold saved tabs, in order. A session always has at least window 1.
pub fn windows(db: &Connection) -> Result<Vec<i64>> {
    let found: Vec<i64> = db.prepare("SELECT DISTINCT window FROM tabs ORDER BY window")?.query_map([], |r| r.get(0))?.collect::<Result<_>>()?;
    Ok(if found.is_empty() { vec![1] } else { found })
}
/// A number no open or saved window uses yet.
pub fn next_window(db: &Connection, open: &[i64]) -> i64 {
    let saved = db.query_row("SELECT COALESCE(MAX(window),0) FROM all_tabs", [], |r| r.get::<_, i64>(0)).unwrap_or(0);
    saved.max(open.iter().copied().max().unwrap_or(0)) + 1
}
/// Remember the tab in front of a window.
pub fn select(db: &Connection, window: i64, tab: i64) -> Result<()> {
    db.execute("INSERT OR REPLACE INTO chosen(window,tab) VALUES(?1,?2)", params![window, tab])?;
    Ok(())
}
/// The tab that was in front of a window, if it still exists there.
pub fn selected(db: &Connection, window: i64) -> Option<i64> {
    db.query_row("SELECT tab FROM chosen JOIN tabs ON tabs.id=chosen.tab AND tabs.window=chosen.window WHERE chosen.window=?", [window], |r| r.get(0))
        .ok()
        .or_else(|| db.query_row("SELECT min(id) FROM tabs WHERE window=?", [window], |r| r.get(0)).ok().flatten())
}
/// Forget a closed window: its tabs and its selection.
pub fn close_window(db: &Connection, window: i64) -> Result<()> {
    db.execute("DELETE FROM tabs WHERE window=?", [window])?;
    db.execute("DELETE FROM temp.ptabs WHERE window=?", [window])?;
    db.execute("DELETE FROM chosen WHERE window=?", [window])?;
    Ok(())
}
pub fn remove(db: &Connection, id: i64) -> Result<()> {
    db.execute(&format!("DELETE FROM {} WHERE id=?", table(id)), [id])?;
    Ok(())
}
/// Rule count and fetch time of a compiled blocklist.
pub fn list(db: &Connection, id: &str) -> Result<(usize, i64)> {
    db.query_row("SELECT rules,fetched FROM lists WHERE id=?", [id], |r| Ok((r.get::<_, i64>(0)? as usize, r.get(1)?)))
}
pub fn set_list(db: &Connection, id: &str, rules: usize, fetched: i64) -> Result<()> {
    db.execute(
        "INSERT INTO lists(id,rules,fetched) VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET rules=?2,fetched=?3",
        params![id, rules as i64, fetched],
    )?;
    Ok(())
}
/// Swap a tab with its neighbour above or below in the same profile. False at an edge.
pub fn move_tab(db: &Connection, id: i64, up: bool) -> Result<bool> {
    if id < 0 {
        return Ok(false);
    }
    let Ok((profile, rank, window)) = db.query_row("SELECT profile,rank,window FROM tabs WHERE id=?", [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, i64>(2)?))) else {
        return Ok(false);
    };
    let query = if up {
        "SELECT id,rank FROM tabs WHERE profile=?1 AND rank<?2 AND window=?3 ORDER BY rank DESC LIMIT 1"
    } else {
        "SELECT id,rank FROM tabs WHERE profile=?1 AND rank>?2 AND window=?3 ORDER BY rank ASC LIMIT 1"
    };
    let Ok((other, other_rank)) = db.query_row(query, params![profile, rank, window], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?))) else {
        return Ok(false);
    };
    db.execute("UPDATE tabs SET rank=?1 WHERE id=?2", params![other_rank, id])?;
    db.execute("UPDATE tabs SET rank=?1 WHERE id=?2", params![rank, other])?;
    Ok(true)
}
pub fn zoom_for(db: &Connection, host: &str) -> Option<f64> {
    db.query_row("SELECT factor FROM zoom WHERE host=?", [host], |r| r.get(0)).ok()
}
pub fn set_zoom(db: &Connection, host: &str, factor: f64) -> Result<()> {
    if (factor - 1.).abs() < 0.01 {
        db.execute("DELETE FROM zoom WHERE host=?", [host])?;
    } else {
        db.execute("INSERT INTO zoom(host,factor) VALUES(?1,?2) ON CONFLICT(host) DO UPDATE SET factor=?2", params![host, factor])?;
    }
    Ok(())
}
pub fn permission(db: &Connection, host: &str, kind: &str) -> Option<bool> {
    db.query_row("SELECT allow FROM permissions WHERE host=?1 AND kind=?2", params![host, kind], |r| r.get::<_, i64>(0)).ok().map(|v| v != 0)
}
pub fn set_permission(db: &Connection, host: &str, kind: &str, allow: bool) -> Result<()> {
    db.execute(
        "INSERT INTO permissions(host,kind,allow) VALUES(?1,?2,?3) ON CONFLICT(host,kind) DO UPDATE SET allow=?3",
        params![host, kind, allow as i64],
    )?;
    Ok(())
}
pub fn has_permissions(db: &Connection, host: &str) -> bool {
    db.query_row("SELECT 1 FROM permissions WHERE host=? LIMIT 1", [host], |_| Ok(())).is_ok()
}
/// Every remembered permission answer: site, kind and whether it was allowed.
pub fn all_permissions(db: &Connection) -> Result<Vec<(String, String, bool)>> {
    db.prepare("SELECT host,kind,allow FROM permissions ORDER BY host,kind")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? != 0)))?
        .collect()
}
pub fn forget_permission(db: &Connection, host: &str, kind: &str) -> Result<()> {
    db.execute("DELETE FROM permissions WHERE host=?1 AND kind=?2", params![host, kind])?;
    Ok(())
}
/// Every site with a zoom level of its own.
pub fn all_zooms(db: &Connection) -> Result<Vec<(String, f64)>> {
    db.prepare("SELECT host,factor FROM zoom ORDER BY host")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
}
pub fn forget_zoom(db: &Connection, host: &str) -> Result<()> {
    db.execute("DELETE FROM zoom WHERE host=?", [host])?;
    Ok(())
}
/// For "Start with a new tab": last session's tabs go, pinned ones stay, and a new tab is added.
pub fn start_fresh(db: &Connection) -> Result<()> {
    db.execute("DELETE FROM tabs WHERE pinned=0", [])?;
    db.execute("INSERT INTO tabs(profile,url) VALUES(?1,'about:blank')", [PERSONAL])?;
    db.execute("UPDATE tabs SET rank=id WHERE rank IS NULL", [])?;
    Ok(())
}
pub fn clear_permissions(db: &Connection, host: &str) -> Result<()> {
    db.execute("DELETE FROM permissions WHERE host=?", [host])?;
    Ok(())
}
#[test]
fn history_drops_one_time_codes() {
    assert_eq!(without_secrets("https://a.example/cb?code=123&state=x"), "https://a.example/cb?state=x");
    assert_eq!(without_secrets("https://a.example/s?q=fish"), "https://a.example/s?q=fish");
    assert_eq!(without_secrets("https://a.example/#access_token=abc"), "https://a.example/");
    assert_eq!(without_secrets("https://a.example/r?TOKEN=1"), "https://a.example/r");
}
#[test]
fn site_settings_list_and_forget() -> Result<()> {
    let db = Connection::open_in_memory()?;
    initialize(&db)?;
    set_permission(&db, "a.example", "camera", true)?;
    set_permission(&db, "b.example", "microphone", false)?;
    set_zoom(&db, "a.example", 1.25)?;
    assert_eq!(all_permissions(&db)?.len(), 2);
    forget_permission(&db, "a.example", "camera")?;
    assert_eq!(all_permissions(&db)?, vec![("b.example".to_owned(), "microphone".to_owned(), false)]);
    assert_eq!(all_zooms(&db)?, vec![("a.example".to_owned(), 1.25)]);
    forget_zoom(&db, "a.example")?;
    assert!(all_zooms(&db)?.is_empty());
    let kept = add_url(&db, PERSONAL, "https://kept.example/")?;
    add_url(&db, WORK, "https://gone.example/")?;
    toggle_pin(&db, kept)?;
    start_fresh(&db)?;
    let left: Vec<String> = tabs(&db)?.into_iter().map(|t| t.url).collect();
    assert!(left.contains(&"https://kept.example/".to_owned()) && !left.contains(&"https://gone.example/".to_owned()));
    assert!(left.contains(&BLANK.to_owned()));
    Ok(())
}
#[test]
fn pinned_tabs_lead_and_tabs_can_be_placed() -> Result<()> {
    let db = Connection::open_in_memory()?;
    initialize(&db)?;
    let first = add_url(&db, PERSONAL, "https://a.example/")?;
    let second = add_url(&db, PERSONAL, "https://b.example/")?;
    let third = add_url(&db, PERSONAL, "https://c.example/")?;
    let mine = |db: &Connection| -> Result<Vec<i64>> {
        Ok(tabs(db)?.into_iter().filter(|t| t.profile == PERSONAL && t.url != BLANK).map(|t| t.id).collect())
    };
    assert!(toggle_pin(&db, third)?);
    assert_eq!(mine(&db)?, vec![third, first, second]);
    place(&db, second, 1)?;
    assert_eq!(mine(&db)?, vec![third, second, first]);
    assert!(!toggle_pin(&db, third)?);
    assert!(!is_pinned(&db, third));
    Ok(())
}
#[test]
fn tabs_move_and_sites_remember() -> Result<()> {
    let db = Connection::open_in_memory()?;
    initialize(&db)?;
    let second = add_url(&db, PERSONAL, "https://b.example/")?;
    let third = add_url(&db, PERSONAL, "https://c.example/")?;
    let other = add_url(&db, WORK, "https://w.example/")?;
    assert!(move_tab(&db, third, true)?);
    let order: Vec<i64> = tabs(&db)?.iter().filter(|t| t.profile == PERSONAL).map(|t| t.id).collect();
    assert_eq!(order, vec![1, third, second]);
    assert!(!move_tab(&db, other, true)?, "a tab stays inside its profile");
    assert!(!move_tab(&db, second, false)?);
    set_zoom(&db, "a.example", 1.25)?;
    assert_eq!(zoom_for(&db, "a.example"), Some(1.25));
    set_zoom(&db, "a.example", 1.0)?;
    assert_eq!(zoom_for(&db, "a.example"), None);
    assert_eq!(permission(&db, "a.example", "camera"), None);
    set_permission(&db, "a.example", "camera", false)?;
    assert_eq!(permission(&db, "a.example", "camera"), Some(false));
    assert!(has_permissions(&db, "a.example"));
    clear_permissions(&db, "a.example")?;
    assert!(!has_permissions(&db, "a.example"));
    Ok(())
}
pub fn list_off(db: &Connection, id: &str) -> bool {
    db.query_row("SELECT 1 FROM lists_off WHERE id=?", [id], |_| Ok(())).is_ok()
}
pub fn list_seen(db: &Connection, id: &str) -> bool {
    db.query_row("SELECT 1 FROM lists_seen WHERE id=?", [id], |_| Ok(())).is_ok()
}
pub fn see_list(db: &Connection, id: &str) -> Result<()> {
    db.execute("INSERT OR IGNORE INTO lists_seen(id) VALUES(?)", [id])?;
    Ok(())
}
pub fn set_list_off(db: &Connection, id: &str, off: bool) -> Result<()> {
    if off {
        db.execute("INSERT OR IGNORE INTO lists_off(id) VALUES(?)", [id])?;
    } else {
        db.execute("DELETE FROM lists_off WHERE id=?", [id])?;
    }
    Ok(())
}
pub fn custom_lists(db: &Connection) -> Result<Vec<String>> {
    db.prepare("SELECT url FROM custom_lists ORDER BY rowid")?.query_map([], |r| r.get(0))?.collect()
}
pub fn add_custom_list(db: &Connection, url: &str) -> Result<()> {
    db.execute("INSERT OR IGNORE INTO custom_lists(url) VALUES(?)", [url])?;
    Ok(())
}
pub fn remove_custom_list(db: &Connection, url: &str, id: &str) -> Result<()> {
    db.execute("DELETE FROM custom_lists WHERE url=?", [url])?;
    db.execute("DELETE FROM lists WHERE id=?", [id])?;
    db.execute("DELETE FROM lists_off WHERE id=?", [id])?;
    Ok(())
}
/// Sites where the user turned blocking off.
pub fn exceptions(db: &Connection) -> Result<Vec<String>> {
    db.prepare("SELECT host FROM exceptions")?.query_map([], |r| r.get(0))?.collect()
}
pub fn set_exception(db: &Connection, host: &str, on: bool) -> Result<()> {
    if on {
        db.execute("INSERT OR IGNORE INTO exceptions(host) VALUES(?)", [host])?;
    } else {
        db.execute("DELETE FROM exceptions WHERE host=?", [host])?;
    }
    Ok(())
}
#[test]
fn list_switches_and_exceptions_persist() -> Result<()> {
    let db = Connection::open_in_memory()?;
    initialize(&db)?;
    assert!(!list_off(&db, "a"));
    set_list_off(&db, "a", true)?;
    assert!(list_off(&db, "a"));
    set_list_off(&db, "a", false)?;
    assert!(!list_off(&db, "a"));
    add_custom_list(&db, "https://lists.example/x.txt")?;
    assert_eq!(custom_lists(&db)?.len(), 1);
    remove_custom_list(&db, "https://lists.example/x.txt", "id")?;
    assert!(custom_lists(&db)?.is_empty());
    set_exception(&db, "shop.example", true)?;
    assert_eq!(exceptions(&db)?, vec!["shop.example".to_owned()]);
    set_exception(&db, "shop.example", false)?;
    assert!(exceptions(&db)?.is_empty());
    Ok(())
}
pub fn pins(db: &Connection) -> Result<Vec<(i64, String, String)>> {
    db.prepare("SELECT position,name,url FROM pins ORDER BY position")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect()
}
pub fn add_pin(db: &Connection, name: &str, url: &str) -> Result<()> {
    db.execute("INSERT INTO pins(name,url) VALUES(?1,?2)", params![name, url])?;
    Ok(())
}
pub fn remove_pin(db: &Connection, position: i64) -> Result<()> {
    db.execute("DELETE FROM pins WHERE position=?", [position])?;
    Ok(())
}
#[test]
fn favourites_seed_once() -> Result<()> {
    let db = Connection::open_in_memory()?;
    initialize(&db)?;
    assert_eq!(pins(&db)?.len(), STARTERS.len());
    for (position, ..) in pins(&db)? {
        remove_pin(&db, position)?;
    }
    add_pin(&db, "Example", "https://example.com/")?;
    initialize(&db)?;
    assert_eq!(pins(&db)?.len(), 1);
    Ok(())
}
pub fn extensions(db: &Connection) -> Result<Vec<String>> {
    db.prepare("SELECT path FROM extensions ORDER BY rowid")?
        .query_map([], |r| r.get(0))?
        .collect()
}
pub fn add_extension(db: &Connection, path: &str) -> Result<()> {
    db.execute("INSERT OR IGNORE INTO extensions(path) VALUES(?)", [path])?;
    Ok(())
}
pub fn remove_extension(db: &Connection, path: &str) -> Result<()> {
    db.execute("DELETE FROM extensions WHERE path=?", [path])?;
    Ok(())
}
#[test]
fn private_tabs_stay_out_of_the_catalog() -> Result<()> {
    let db = Connection::open_in_memory()?;
    initialize(&db)?;
    let first = add_url(&db, PRIVATE, "https://secret.example/")?;
    let second = add(&db, PRIVATE)?;
    assert_eq!((first, second), (-1, -2));
    assert_eq!(tabs(&db)?.len(), 3);
    assert_eq!(db.query_row("SELECT count(*) FROM main.tabs", [], |r| r.get::<_, i64>(0))?, 1);
    db.execute(&format!("UPDATE {} SET title='x' WHERE id=?", table(first)), [first])?;
    remove(&db, first)?;
    assert_eq!(tabs(&db)?.iter().filter(|t| t.profile == PRIVATE).count(), 1);
    add_extension(&db, "/a")?;
    add_extension(&db, "/a")?;
    assert_eq!(extensions(&db)?, vec!["/a".to_owned()]);
    remove_extension(&db, "/a")?;
    assert!(extensions(&db)?.is_empty());
    Ok(())
}
#[test]
fn windows_keep_their_own_tabs() -> Result<()> {
    let db = Connection::open_in_memory()?;
    // A session saved before windows existed: one tab and the old selection.
    db.execute_batch(
        "CREATE TABLE tabs(id INTEGER PRIMARY KEY, profile TEXT NOT NULL, url TEXT NOT NULL);
         INSERT INTO tabs(profile,url) VALUES('5CC41CD3-A514-470D-803A-178601B2B491','https://a.example/');
         CREATE TABLE selection(singleton INTEGER PRIMARY KEY CHECK(singleton=1), tab INTEGER NOT NULL);
         INSERT INTO selection VALUES(1,1);",
    )?;
    initialize(&db)?;
    assert_eq!(windows(&db)?, vec![1]);
    assert_eq!(tabs(&db)?[0].window, 1);
    assert_eq!(selected(&db, 1), Some(1));
    let second = next_window(&db, &[1]);
    assert_eq!(second, 2);
    let b = add_in(&db, second, PERSONAL, "https://b.example/")?;
    let c = add_in(&db, second, PERSONAL, "https://c.example/")?;
    let hidden = add_in(&db, second, PRIVATE, "https://p.example/")?;
    select(&db, second, c)?;
    assert_eq!(windows(&db)?, vec![1, 2]);
    assert_eq!(selected(&db, second), Some(c));
    assert_eq!(window_of(&db, hidden), Some(second));
    // Moving within a window ignores tabs in other windows.
    assert!(move_tab(&db, c, true)?);
    assert!(!move_tab(&db, c, true)?, "the first tab of window 2 is at the edge");
    // A tab moved to window 1 goes to the end there, and the selection it left is not kept.
    set_window(&db, c, 1)?;
    let first: Vec<i64> = tabs(&db)?.into_iter().filter(|t| t.window == 1).map(|t| t.id).collect();
    assert_eq!(first, vec![1, c]);
    assert_eq!(selected(&db, second), Some(b));
    close_window(&db, second)?;
    assert_eq!(windows(&db)?, vec![1]);
    assert!(tabs(&db)?.iter().all(|t| t.window == 1));
    // Opening again keeps what was migrated.
    initialize(&db)?;
    assert_eq!(selected(&db, 1), Some(1));
    Ok(())
}
/// Record a finished page load in the local history.
/// Query parameters that carry one-time codes, tokens or keys. History keeps the address
/// without them.
const SECRET_PARAMS: [&str; 14] = [
    "code", "token", "access_token", "id_token", "refresh_token", "auth", "otp", "key", "apikey", "password", "pass", "session", "sig", "signature",
];
pub fn without_secrets(url: &str) -> String {
    let (url, fragment) = url.split_once('#').map(|(u, f)| (u, Some(f))).unwrap_or((url, None));
    let (base, query) = url.split_once('?').unwrap_or((url, ""));
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            let name = pair.split('=').next().unwrap_or("").to_ascii_lowercase();
            !pair.is_empty() && !SECRET_PARAMS.contains(&name.as_str())
        })
        .collect();
    let mut out = base.to_owned();
    if !kept.is_empty() {
        out.push('?');
        out.push_str(&kept.join("&"));
    }
    if let Some(f) = fragment.filter(|f| !f.contains("token")) {
        out.push('#');
        out.push_str(f);
    }
    out
}
pub fn visit(db: &Connection, url: &str, title: &str) -> Result<()> {
    let url = &without_secrets(url);
    db.execute(
        "INSERT INTO history(url,title,visits,last) VALUES(?1,?2,1,unixepoch())
         ON CONFLICT(url) DO UPDATE SET title=?2,visits=visits+1,last=unixepoch()",
        params![url, title],
    )?;
    Ok(())
}
/// Pages whose title or address contains the text, most visited first.
pub fn recall(db: &Connection, text: &str, limit: usize) -> Result<Vec<(String, String)>> {
    let like = format!("%{}%", text.replace(['%', '_'], ""));
    db.prepare("SELECT url,title FROM history WHERE url LIKE ?1 OR title LIKE ?1 ORDER BY visits DESC,last DESC LIMIT ?2")?
        .query_map(params![like, limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
}
#[test]
fn history_counts_visits() -> Result<()> {
    let db = Connection::open_in_memory()?;
    initialize(&db)?;
    visit(&db, "https://a.example/", "Alpha")?;
    visit(&db, "https://b.example/", "Beta alpha")?;
    visit(&db, "https://b.example/", "Beta alpha")?;
    let found = recall(&db, "alpha", 5)?;
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].0, "https://b.example/");
    assert!(recall(&db, "gamma", 5)?.is_empty());
    Ok(())
}
#[test]
fn restore_collection() -> Result<()> {
    let db = Connection::open_in_memory()?;
    initialize(&db)?;
    for _ in 1..100 {
        add(&db, WORK)?;
    }
    initialize(&db)?;
    let rows = tabs(&db)?;
    assert_eq!(rows.len(), 100);
    assert_eq!(rows[0].profile, PERSONAL);
    assert_eq!(rows[99].profile, WORK);
    Ok(())
}
#[test]
fn upgrade_and_close() -> Result<()> {
    let db = Connection::open_in_memory()?;
    db.execute_batch(
        "CREATE TABLE tabs(id INTEGER PRIMARY KEY, profile TEXT NOT NULL, url TEXT NOT NULL);
         INSERT INTO tabs(profile,url) VALUES('p','https://example.com/');",
    )?;
    initialize(&db)?;
    let id = add_url(&db, WORK, "https://example.org/")?;
    assert_eq!(tabs(&db)?.len(), 2);
    assert_eq!(tabs(&db)?[0].title, "");
    remove(&db, id)?;
    assert_eq!(tabs(&db)?.len(), 1);
    Ok(())
}
/// One saved page and the folder it sits in. The top level has an empty folder name.
#[derive(Debug, PartialEq)]
pub struct Bookmark {
    pub id: i64,
    pub folder: String,
    pub title: String,
    pub url: String,
}
/// Save a page. Returns false when the address is already bookmarked.
pub fn add_bookmark(db: &Connection, folder: &str, title: &str, url: &str) -> Result<bool> {
    let added = db.execute(
        "INSERT INTO bookmarks(folder,title,url,added) SELECT ?1,?2,?3,unixepoch() WHERE NOT EXISTS(SELECT 1 FROM bookmarks WHERE url=?3)",
        params![folder, title, url],
    )?;
    Ok(added > 0)
}
pub fn remove_bookmark(db: &Connection, id: i64) -> Result<()> {
    db.execute("DELETE FROM bookmarks WHERE id=?", [id])?;
    Ok(())
}
/// Bookmarks whose title or address contains the text, by folder and then by when they were added.
/// An empty text lists them all.
pub fn bookmarks(db: &Connection, text: &str) -> Result<Vec<Bookmark>> {
    let like = format!("%{}%", text.replace(['%', '_'], ""));
    db.prepare("SELECT id,folder,title,url FROM bookmarks WHERE url LIKE ?1 OR title LIKE ?1 ORDER BY folder,id")?
        .query_map([like], |r| Ok(Bookmark { id: r.get(0)?, folder: r.get(1)?, title: r.get(2)?, url: r.get(3)? }))?
        .collect()
}
/// The folder names in use, for a folder picker. Nothing in the window needs it yet.
#[allow(dead_code)]
pub fn bookmark_folders(db: &Connection) -> Result<Vec<String>> {
    db.prepare("SELECT DISTINCT folder FROM bookmarks ORDER BY folder")?.query_map([], |r| r.get(0))?.collect()
}
/// Bookmarks matching a search, as address and title, for the command palette.
pub fn search_bookmarks(db: &Connection, text: &str, limit: usize) -> Result<Vec<(String, String)>> {
    let mut found: Vec<(String, String)> = bookmarks(db, text)?.into_iter().map(|b| (b.url, b.title)).collect();
    found.truncate(limit);
    Ok(found)
}
/// Add imported pages inside one transaction. Returns how many were new.
pub fn import_bookmarks(db: &Connection, items: &[(String, String, String)]) -> Result<usize> {
    db.execute_batch("BEGIN")?;
    let mut added = 0;
    for (folder, title, url) in items {
        match add_bookmark(db, folder, title, url) {
            Ok(new) => added += new as usize,
            Err(e) => {
                let _ = db.execute_batch("ROLLBACK");
                return Err(e);
            }
        }
    }
    db.execute_batch("COMMIT")?;
    Ok(added)
}
#[test]
fn bookmarks_keep_folders_and_skip_duplicates() -> Result<()> {
    let db = Connection::open_in_memory()?;
    initialize(&db)?;
    assert!(add_bookmark(&db, "", "Alpha", "https://a.example/")?);
    assert!(!add_bookmark(&db, "News", "Alpha again", "https://a.example/")?);
    assert!(add_bookmark(&db, "News", "Beta", "https://b.example/x")?);
    assert_eq!(bookmark_folders(&db)?, vec!["".to_owned(), "News".to_owned()]);
    assert_eq!(bookmarks(&db, "")?.len(), 2);
    assert_eq!(search_bookmarks(&db, "b.example", 5)?, vec![("https://b.example/x".to_owned(), "Beta".to_owned())]);
    let more = vec![
        ("".to_owned(), "Alpha".to_owned(), "https://a.example/".to_owned()),
        ("Misc".to_owned(), "Gamma".to_owned(), "https://c.example/".to_owned()),
    ];
    assert_eq!(import_bookmarks(&db, &more)?, 1);
    let id = bookmarks(&db, "gamma")?[0].id;
    remove_bookmark(&db, id)?;
    assert!(bookmarks(&db, "gamma")?.is_empty());
    Ok(())
}
/// History grouped by the local day of the last visit, newest day first. Each day carries its
/// own `YYYY-MM-DD` key, and its pages as address and title, newest first.
pub fn history_by_day(db: &Connection, text: &str, limit: usize) -> Result<Vec<(String, Vec<(String, String)>)>> {
    let like = format!("%{}%", text.replace(['%', '_'], ""));
    let rows: Vec<(String, String, String)> = db
        .prepare("SELECT date(last,'unixepoch','localtime'),url,title FROM history WHERE url LIKE ?1 OR title LIKE ?1 ORDER BY last DESC LIMIT ?2")?
        .query_map(params![like, limit as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_>>()?;
    let mut days: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for (day, url, title) in rows {
        match days.last_mut() {
            Some((last, pages)) if *last == day => pages.push((url, title)),
            _ => days.push((day, vec![(url, title)])),
        }
    }
    Ok(days)
}
/// The local dates of today and yesterday, to name those days in a list.
pub fn today_and_yesterday(db: &Connection) -> Result<(String, String)> {
    db.query_row("SELECT date('now','localtime'),date('now','localtime','-1 day')", [], |r| Ok((r.get(0)?, r.get(1)?)))
}
pub fn delete_visit(db: &Connection, url: &str) -> Result<()> {
    db.execute("DELETE FROM history WHERE url=?", [url])?;
    Ok(())
}
pub fn delete_day(db: &Connection, day: &str) -> Result<()> {
    db.execute("DELETE FROM history WHERE date(last,'unixepoch','localtime')=?", [day])?;
    Ok(())
}
#[test]
fn history_groups_by_day_and_deletes() -> Result<()> {
    let db = Connection::open_in_memory()?;
    initialize(&db)?;
    // The first two visits are 100 seconds apart and the third is almost six days later.
    for (url, title, last) in [("https://a.example/", "Alpha", 1_700_000_000), ("https://b.example/", "Beta", 1_700_000_100), ("https://c.example/", "Gamma", 1_700_500_000)] {
        db.execute("INSERT INTO history(url,title,visits,last) VALUES(?1,?2,1,?3)", params![url, title, last])?;
    }
    let days = history_by_day(&db, "", 50)?;
    assert_eq!(days.len(), 2);
    assert_eq!(days[0].1[0].0, "https://c.example/");
    assert_eq!(days[1].1[0].0, "https://b.example/", "newest first inside a day");
    assert_eq!(history_by_day(&db, "alpha", 50)?.len(), 1);
    delete_visit(&db, "https://b.example/")?;
    assert_eq!(history_by_day(&db, "", 50)?[1].1.len(), 1);
    delete_day(&db, &days[0].0)?;
    let left = history_by_day(&db, "", 50)?;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].1[0].0, "https://a.example/");
    assert!(today_and_yesterday(&db)?.0 > today_and_yesterday(&db)?.1);
    Ok(())
}

/// Highlight colours the reader offers. Anything else is refused.
pub const COLOURS: [&str; 4] = ["yellow", "green", "blue", "pink"];
pub struct Highlight {
    pub id: i64,
    pub url: String,
    pub quote: String,
    pub prefix: String,
    pub suffix: String,
    pub colour: String,
    pub note: String,
}
/// Small binary values, such as the bookmark that lets fis reopen a folder the user chose.
pub fn blob(db: &Connection, key: &str) -> Option<Vec<u8>> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS blobs(key TEXT PRIMARY KEY, value BLOB NOT NULL)").ok()?;
    db.query_row("SELECT value FROM blobs WHERE key=?", [key], |r| r.get::<_, Vec<u8>>(0)).ok().filter(|v| !v.is_empty())
}
/// Store a value; an empty one removes it.
pub fn set_blob(db: &Connection, key: &str, value: &[u8]) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS blobs(key TEXT PRIMARY KEY, value BLOB NOT NULL)")?;
    if value.is_empty() {
        db.execute("DELETE FROM blobs WHERE key=?", [key])?;
    } else {
        db.execute("INSERT OR REPLACE INTO blobs(key,value) VALUES(?1,?2)", params![key, value])?;
    }
    Ok(())
}
/// The title last seen for a page, from history or an open tab.
pub fn page_title(db: &Connection, url: &str) -> Option<String> {
    let key = page_key(url);
    db.query_row("SELECT title FROM history WHERE url=?1 OR url=?2 LIMIT 1", params![key, without_secrets(&key)], |r| r.get::<_, String>(0))
        .ok()
        .filter(|t| !t.is_empty())
        .or_else(|| db.query_row("SELECT title FROM all_tabs WHERE url=?1 AND title<>'' LIMIT 1", [&key], |r| r.get(0)).ok())
}
pub fn init_highlights(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS highlights(id INTEGER PRIMARY KEY, url TEXT NOT NULL, quote TEXT NOT NULL, prefix TEXT NOT NULL, suffix TEXT NOT NULL, colour TEXT NOT NULL, note TEXT NOT NULL DEFAULT '', created INTEGER NOT NULL);
        CREATE INDEX IF NOT EXISTS highlights_url ON highlights(url);")
}
/// The key highlights are filed under: the address without its fragment.
pub fn page_key(url: &str) -> String {
    url.split('#').next().unwrap_or(url).to_owned()
}
pub fn add_highlight(db: &Connection, url: &str, quote: &str, prefix: &str, suffix: &str, colour: &str, note: &str) -> Result<i64> {
    db.execute(
        "INSERT INTO highlights(url,quote,prefix,suffix,colour,note,created) VALUES(?1,?2,?3,?4,?5,?6,strftime('%s','now'))",
        params![page_key(url), quote, prefix, suffix, colour, note],
    )?;
    Ok(db.last_insert_rowid())
}
fn highlight_row(r: &rusqlite::Row) -> Result<Highlight> {
    Ok(Highlight { id: r.get(0)?, url: r.get(1)?, quote: r.get(2)?, prefix: r.get(3)?, suffix: r.get(4)?, colour: r.get(5)?, note: r.get(6)? })
}
pub fn highlights(db: &Connection, url: &str) -> Result<Vec<Highlight>> {
    db.prepare("SELECT id,url,quote,prefix,suffix,colour,note FROM highlights WHERE url=? ORDER BY id")?
        .query_map([page_key(url)], highlight_row)?
        .collect()
}
pub fn all_highlights(db: &Connection) -> Result<Vec<Highlight>> {
    db.prepare("SELECT id,url,quote,prefix,suffix,colour,note FROM highlights ORDER BY url, id")?
        .query_map([], highlight_row)?
        .collect()
}
/// Change the colour or the note of a highlight on one page. False when none matched.
pub fn update_highlight(db: &Connection, url: &str, id: i64, colour: Option<&str>, note: Option<&str>) -> Result<bool> {
    let key = page_key(url);
    let mut changed = 0;
    if let Some(colour) = colour {
        changed += db.execute("UPDATE highlights SET colour=?1 WHERE id=?2 AND url=?3", params![colour, id, key])?;
    }
    if let Some(note) = note {
        changed += db.execute("UPDATE highlights SET note=?1 WHERE id=?2 AND url=?3", params![note, id, key])?;
    }
    Ok(changed > 0)
}
pub fn delete_highlight(db: &Connection, url: &str, id: i64) -> Result<bool> {
    Ok(db.execute("DELETE FROM highlights WHERE id=?1 AND url=?2", params![id, page_key(url)])? > 0)
}
#[test]
fn highlights_add_list_update_delete() -> Result<()> {
    let db = Connection::open_in_memory()?;
    initialize(&db)?;
    let a = add_highlight(&db, "https://a.example/post#part", "a quote", "before ", " after", "yellow", "")?;
    let b = add_highlight(&db, "https://a.example/post", "second", "", "", "pink", "remember")?;
    add_highlight(&db, "https://b.example/", "elsewhere", "", "", "blue", "")?;
    let here = highlights(&db, "https://a.example/post#other")?;
    assert_eq!(here.len(), 2, "the fragment is not part of the key");
    assert_eq!((here[0].id, here[1].id), (a, b));
    assert_eq!(here[0].prefix, "before ");
    assert_eq!(all_highlights(&db)?.len(), 3);
    assert!(update_highlight(&db, "https://a.example/post", a, Some("green"), Some("note"))?);
    let now = &highlights(&db, "https://a.example/post")?[0];
    assert_eq!((now.colour.as_str(), now.note.as_str()), ("green", "note"));
    assert!(!update_highlight(&db, "https://b.example/", a, Some("blue"), None)?, "another page's highlight is not touched");
    assert!(!delete_highlight(&db, "https://b.example/", a)?);
    assert!(delete_highlight(&db, "https://a.example/post", a)?);
    assert_eq!(highlights(&db, "https://a.example/post")?.len(), 1);
    Ok(())
}
#[test]
fn old_host_permissions_become_https_origins() -> Result<()> {
    let db = Connection::open_in_memory()?;
    initialize(&db)?;
    db.execute("INSERT INTO permissions(host,kind,allow) VALUES('a.example','camera',1)", [])?;
    set_permission(&db, "http://a.example:8080", "camera", false)?;
    initialize(&db)?;
    assert_eq!(permission(&db, "https://a.example", "camera"), Some(true));
    assert_eq!(permission(&db, "http://a.example:8080", "camera"), Some(false), "other schemes and ports keep their own answer");
    assert_eq!(permission(&db, "a.example", "camera"), None);
    Ok(())
}
