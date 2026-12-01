# What fis still needs to be a mature browser

Ordered by how much each one matters for daily use. "Blocked" means it needs something
outside the code, such as an Apple entitlement or an account. Those are tracked as issues on
the GitHub repository.

## Before anyone else can rely on it

| Need | Why it matters | State |
|---|---|---|
| Signed, notarized builds and an updater | Without them nobody else can install fis safely, and security fixes to the shell never arrive | Scripts exist. Needs a Developer ID. Blocked on that |
| Real-site testing with accounts | Google, Microsoft, banking and video sites each break embedded browsers in their own way | Not done. Needs test accounts |
| Passkeys | Many sites now offer only passkeys | Blocked: third-party browsers need an entitlement from Apple |
| Protected video (Netflix and similar) | Common expectation of a browser | fis offers the same DRM and streaming features as Safari: FairPlay, Clear Key, Media Source Extensions, HLS, HEVC, picture in picture (`results/drm-check.txt`). Playing a real Netflix title still needs an account to try |
| A security review | A browser handles passwords, payments and untrusted code | A code review by an AI reviewer is done and its main findings are fixed, see [security.md](security.md). An independent human review is still needed |
| Crash and data-loss safety | Database writes are synchronous on the main thread, with no backup of the session | Partly: pages reload after a crash, tabs restore |

## Everyday features still missing

| Need | State |
|---|---|
| Downloads list with progress, pause, and reveal in Finder | Built, for the current session. No pause or resume |
| Tab drag to reorder, pin, duplicate, mute | Drag within a group, pin (pinned tabs stay on top and never sleep), duplicate, move by shortcut. No muting: WebKit has no public mute switch |
| More than one window, and moving tabs between them | Built: New Window (Cmd+N) opens a full window with its own sidebar, tabs and panels. Move Tab to Other Window (Shift+Cmd+M) sends the front tab to the next window, or to a new one. Closing a window closes its tabs, which Reopen Closed Tab can bring back one at a time; quitting keeps every window, and relaunch restores each with its own front tab and frame. Dragging a tab between windows is not built |
| Address bar suggestions from history and favourites as you type | Built |
| A history page with search and delete by day | Built as a native window (Cmd+Y): grouped by day, search as you type, delete one page or a whole day. Shows the last visit per page |
| Bookmarks beyond twelve favourites, with folders | Built: Bookmark This Page (Cmd+Shift+B), a Bookmarks tab in the history window, palette search. Folders are one level of names, with no moving or renaming |
| Import from Safari, Chrome and Firefox | Bookmarks only, through File, Import Bookmarks (Safari plist, Chrome JSON, HTML export). Untested against the sandbox panel. No history, passwords or cookies |
| Sign-in prompts for HTTP authentication and client certificates | HTTP authentication built, untested against a real server. No client certificates |
| A certificate viewer and clear warnings for invalid certificates | WebKit's error only |
| Per-site permissions list (camera, microphone, motion, pop-ups) | Settings > Site settings lists every remembered answer, every site with blocking off and every zoom, each with a remove button |
| Per-site settings: zoom level, JavaScript, user agent | Zoom is per site. The others are global |
| Reader view, translate, picture in picture controls | Reader view built (Shift-Cmd-R): own extractor, Paper, Sepia and Night themes, highlights and notes saved per page, a list of all highlights. Images are dropped, not offered. Not tested on a wide range of sites. Translate and picture in picture not built |
| Full keyboard shortcut editor | Fixed shortcuts |
| Split view, nested folders, themes | Not built |
| Sync between devices | Not built |
| PDF toolbar and saving a page | WebKit's built-in viewer only |

## Quality work

| Need | State |
|---|---|
| Accessibility pass: VoiceOver, keyboard-only use, high contrast, larger text | Labels are set. Not audited |
| Light appearance | Dark, Light, or match the system, chosen in Settings. Panels use the system Liquid Glass on macOS 26 |
| Localisation | English only |
| Automated UI tests and continuous integration | Unit tests, loopback probes, and a 50-site scan (`fis --scan`, lab builds only). No continuous integration |
| Performance numbers after the redesign | Earlier benchmarks predate it |
| Thousands of tabs: virtualised sidebar | Rows are rebuilt each change |

## Extensions

| Need | State |
|---|---|
| Sign in and autofill with Bitwarden and 1Password | They load. Untested past the first screen |
| Per-site extension permissions and an "ask on click" mode | All requested access is granted at install |
| Install from a store or a link, with updates | Manual folder or zip only |
| The WebExtension APIs WebKit lacks, for real (notifications, downloads) | Inert stand-ins |

## Privacy

See [privacy-gaps.md](privacy-gaps.md). The largest are hiding your IP address, a list of
what was blocked on a page, and fingerprint resistance outside Lockdown Mode.
