use super::*;
use objc2::runtime::Sel;

const COMMAND: u8 = 0;
const OPTION: u8 = 1;
type Entry = (&'static str, Sel, &'static str, u8);

/// Every item travels the responder chain. Browser commands reach the key window's
/// controller as its delegate, or the application delegate when another window is in
/// front. They are left out for the headless probe modes, which have no browser window.
pub fn install(app: &NSApplication, m: MainThreadMarker, browser: bool) {
    let bar = NSMenu::new(m);
    let standard: Vec<(&str, Vec<Entry>)> = vec![
        (
            "fis",
            vec![
                ("Hide fis", sel!(hide:), "h", COMMAND),
                ("Quit fis", sel!(terminate:), "q", COMMAND),
            ],
        ),
        (
            "Edit",
            vec![
                ("Undo", sel!(undo:), "z", COMMAND),
                ("Redo", sel!(redo:), "Z", COMMAND),
                ("Cut", sel!(cut:), "x", COMMAND),
                ("Copy", sel!(copy:), "c", COMMAND),
                ("Paste", sel!(paste:), "v", COMMAND),
                ("Select All", sel!(selectAll:), "a", COMMAND),
            ],
        ),
    ];
    let commands: Vec<(&str, Vec<Entry>)> = vec![
        (
            "File",
            vec![
                ("New Tab", sel!(newTab:), "t", COMMAND),
                ("New Window", sel!(newWindow:), "n", COMMAND),
                ("New Private Tab", sel!(newPrivateTab:), "N", COMMAND),
                ("Open File\u{2026}", sel!(openFile:), "o", COMMAND),
                ("Mark Up PDF", sel!(markupPdf:), "E", COMMAND),
                ("New Profile\u{2026}", sel!(newProfile:), "", COMMAND),
                ("Open Location", sel!(focusAddress:), "l", COMMAND),
                ("Command Palette", sel!(openPalette:), "k", COMMAND),
                ("Reopen Closed Tab", sel!(reopenTab:), "T", COMMAND),
                ("Close Tab", sel!(closeTab:), "w", COMMAND),
                ("Close Window", sel!(performClose:), "W", COMMAND),
                ("Bookmark This Page", sel!(bookmarkPage:), "B", COMMAND),
                ("Save Book to Vault", sel!(saveBook:), "", COMMAND),
                ("Ask an Agent\u{2026}", sel!(askAgent:), "A", COMMAND),
                ("Import Bookmarks\u{2026}", sel!(importBookmarks:), "", COMMAND),
                ("Print\u{2026}", sel!(printPage:), "p", COMMAND),
            ],
        ),
        (
            "View",
            vec![
                ("Toggle Sidebar", sel!(toggleSidebar:), "s", COMMAND),
                ("Reload Page", sel!(reload:), "r", COMMAND),
                ("Reload Ignoring Cache", sel!(reloadHard:), "r", OPTION),
                ("Reader Mode", sel!(toggleReader:), "R", COMMAND),
                ("Find in Page", sel!(findOpen:), "f", COMMAND),
                ("Find Next", sel!(findEnter:), "g", COMMAND),
                ("Zoom In", sel!(zoomIn:), "=", COMMAND),
                ("Zoom Out", sel!(zoomOut:), "-", COMMAND),
                ("Actual Size", sel!(zoomReset:), "0", COMMAND),
                ("Sleep Background Tabs", sel!(sleepOthers:), "h", OPTION),
            ],
        ),
        (
            "History",
            vec![
                ("Back", sel!(back:), "[", COMMAND),
                ("Forward", sel!(forward:), "]", COMMAND),
                ("Show All History", sel!(showHistory:), "y", COMMAND),
                ("Show All Bookmarks", sel!(showBookmarks:), "", COMMAND),
                ("Show All Highlights", sel!(showHighlights:), "", COMMAND),
            ],
        ),
        (
            "Develop",
            vec![
                ("View Page Source", sel!(viewSource:), "u", OPTION),
                ("Copy Page Address", sel!(copyAddress:), "C", COMMAND),
            ],
        ),
        (
            "Tabs",
            vec![
                ("Next Tab", sel!(nextTab:), "}", COMMAND),
                ("Previous Tab", sel!(previousTab:), "{", COMMAND),
                ("Move Tab Up", sel!(moveTabUp:), "\u{f700}", OPTION),
                ("Move Tab Down", sel!(moveTabDown:), "\u{f701}", OPTION),
                ("Duplicate Tab", sel!(duplicateTab:), "D", COMMAND),
                ("Move Tab to Other Window", sel!(moveTabToWindow:), "M", COMMAND),
                ("Pin or Unpin Tab", sel!(pinTab:), "p", COMMAND | OPTION),
                ("Split View with Next Tab", sel!(splitNext:), "\\", COMMAND),
            ],
        ),
    ];
    let add = |groups: Vec<(&str, Vec<Entry>)>| {
        for (title, items) in groups {
            let root = NSMenuItem::new(m);
            let menu = NSMenu::initWithTitle(NSMenu::alloc(m), &ns(title));
            for (label, action, key, modifier) in items {
                let item = unsafe {
                    menu.addItemWithTitle_action_keyEquivalent(&ns(label), Some(action), &ns(key))
                };
                if modifier == OPTION {
                    item.setKeyEquivalentModifierMask(
                        NSEventModifierFlags::Command | NSEventModifierFlags::Option,
                    );
                }
            }
            bar.addItem(&root);
            root.setSubmenu(Some(&menu));
        }
    };
    let mut standard = standard.into_iter();
    add(standard.next().into_iter().collect());
    if browser {
        let mut commands = commands.into_iter();
        add(commands.next().into_iter().collect());
        add(standard.collect());
        add(commands.collect());
    } else {
        add(standard.collect());
    }
    app.setMainMenu(Some(&bar));
}
