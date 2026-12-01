# fis reference

The full description of what fis does, its settings, privacy modes, extensions, and how to reproduce the measurements. The short version is the [README](../README.md).

<img src="images/icon.png" width="96" alt="fis's icon: a streamlined blue and yellow fish">

A native ARM64 browser for macOS 26+. The Rust shell hosts system WKWebView inside AppKit, with no web-based chrome. Tabs live in a translucent sidebar grouped by login profile. Each profile owns its persistent WebKit store. SQLite keeps the tab catalog and local history.

## Current interface

![fis browsing a page: favourites with site icons, profile folders and the Add-ons section](images/browsing.jpg)

- **Sidebar.** Address field, favourites with their site icons, then tabs in **Personal** and **Work** folders. The folders are separate login profiles. Sleeping tabs are dimmed. The footer counts live and sleeping pages and holds the sleep button.
- **Glass.** On macOS 26 the panels, the address field and the footer buttons use the system's Liquid Glass, so the page behind shows through, bent and blurred, with a thin bright rim. Privacy modes are a segmented capsule. Settings has Dark, Light and Match the system.
- **Tabs.** Drag a tab up or down within its folder. Pin a tab with Option-Command-P: it moves to the top of its folder, shows a pin instead of a close button, and is never put to sleep.
- **Reading mode.** Shift-Command-R, or the book button in the address field, turns the page into a quiet single column: no ads, images, menus or comments, set in a serif face on Paper, Sepia or Night, with text size and column width of your choosing and an estimated reading time. I read the page with a small extractor of my own that runs in a separate script world, then build a new document from its plain text and show it in a separate web view with no network and no cookies, so nothing from the page runs. Select text to highlight it in one of four colours or to add a note. The Notes button lists them in order and copies them as Markdown, and History, Show All Highlights lists them across pages. Highlights are matched to the text again by quote when you reopen a page. In Settings, General, Save to Obsidian picks your vault (or any folder) once; from then on each page with highlights is a Markdown note in a `fis` folder there, with the source address and tags as properties, rewritten whenever a highlight or note changes. Private tabs keep theirs in memory only and never write a note. Reload Ignoring Cache moved to Option-Command-R.
- **Bookmarks and history.** Bookmark This Page (Shift-Command-B), Import Bookmarks from a Safari, Chrome or HTML export, and Show All History (Command-Y) with search and delete by day. Bookmarks also show up in the command palette.
- **Favourites.** The star in the address field, or Cmd+D, adds the current page or takes it out again, up to twelve. The Favourites menu opens them. A new installation starts with Hacker News, X, ChatGPT, GitHub, YouTube, Gmail, Wikipedia and Reddit.
- **Site logos.** Tabs, favourites and suggestions always show the site's own logo, never letters. Each is fetched once from that site in a cookie-less session and cached by host. If a site refuses, DuckDuckGo's icon service is asked instead, which learns only the site's name. Favourites are fetched at first launch, before you visit them. Private tabs keep logos in memory only. A site with no logo at all gets a plain globe.
- **Add-ons.** [One button in the sidebar footer opens a panel](images/addons.jpg) listing your extensions, each with its popup, its settings page and a remove button, and below them Autofill.
- **Privacy panel.** [The shield beside the Add-ons button](images/privacy.jpg) switches between Relaxed, Balanced and Private, turns blocking off for the site in front, and clears history or website data. The blocklists are one summary line that opens to turn each list on or off, add a list by its address, or update them.
- **Autofill.** Save cards and contact details in the panel, then click one to type it into the page you are on. Entries live in a single macOS Keychain item, never in fis's database. A card asks for confirmation naming the site first, and only its last four digits are ever shown. Security codes are never saved. Fields inside cross-site frames, which many payment forms use, cannot be filled yet.
- **New tab.** [An ASCII pond](images/new-tab.jpg) behind the search field: still water and a few small fish that drift while the page is visible. It is native text that only moves, and idles near 1% CPU. Settings can swap it for an animated shark scene or for nothing.
- **Shark scene (optional).** Drawn by the MIT-licensed [ascii-sharks](https://github.com/stackedlol/ascii-sharks) engine, vendored in `vendor/ascii-sharks` and recoloured to fis's palette. It runs in a sealed page with no network or storage, only while a new tab is showing, slowed and capped at 10 frames a second. It still used about a third of a CPU core when measured, so it is off by default.
- **Address field.** Suggestions appear as you type: what you typed first, then matching open tabs, favourites and history. Type an address, a bare host or a search. Hosts are opened over HTTPS. Anything else goes to the search engine chosen in Settings.
- **Command palette.** [Cmd+K searches open tabs, favourites and local history](images/palette.jpg). The search runs on this Mac only.
- **Pages.** Back, forward, swipe navigation, pinch zoom, reload, a loading bar, find in page, print, full-screen video, new windows and popups opened as tabs with their opener intact, Command-click into a background tab, file pickers, JavaScript alert, confirm and prompt dialogs, camera and microphone prompts, and downloads to the Downloads folder.
- **Downloads.** A footer button lists this session's downloads with progress, and shows a finished file in Finder.
- **Tabs.** Option+Cmd+Up and Down move the current tab within its profile. Shift+Cmd+D duplicates it.
- **Sites remember.** Zoom is kept per site. Camera, microphone and motion prompts have a "Remember for this site" box, and the Privacy panel can forget those choices. Sites that ask with HTTP authentication get a sign-in sheet, kept for the session only.
- **Default browser.** fis accepts links from other apps and opens each in a new tab. Choose it in System Settings, Desktop & Dock, Default web browser.
- **Staying up.** A page whose web process crashes reloads in place. The window remembers its size and position.
- **Windows.** Each window has its own sidebar, tabs and panels, and shares favourites, extensions, downloads and settings with the others. A tab can move to another window. Closing a window closes its tabs; quitting keeps them all, and the next launch reopens every window.
- **Split view.** Right-click a tab and choose Open in Split View, or drag it from the sidebar onto the page, and it opens beside the tab in front, each taking half the window; the blue outline shows which half it will take. Tabs > Split View with Next Tab (Cmd+\\) does the same from the keyboard. Clicking a half brings it to the front, with the address field and the keyboard. The cross in the top right corner of either half closes that half, and the other takes the whole window again. Choosing any other tab ends the split. The same right-click menu pins a tab, moves it to another window or closes it.
- **Profiles.** Personal and Work come first, and File > New Profile adds more (School, Clients, anything). Each profile has its own cookies, logins, site data and extension storage. Right-click a profile in the sidebar, or open Settings > Tabs, to rename or delete one; deleting erases its website data from this Mac.
- **Private tabs.** Shift+Cmd+N opens a tab in a throwaway website store. Private tabs are kept in memory only: no catalog row, no history, no reopen, no extensions. Closing the last one discards the store.

| Shortcut | Action |
|---|---|
| Cmd+, | Settings |
| Cmd+T, Cmd+W, Shift+Cmd+T | New tab, close tab, reopen closed tab |
| Shift+Cmd+N | New private tab |
| Cmd+N, Shift+Cmd+W | New window, close window |
| Shift+Cmd+M | Move the front tab to the other window, or to a new one |
| Cmd+F, Cmd+G | Find in page, find next |
| Cmd+L, Cmd+K | Address field, command palette |
| Cmd+D, Cmd+1 to Cmd+9 | Add a favourite, open a favourite |
| Cmd+P | Print |
| Shift+Cmd+R, Option+Cmd+U, Shift+Cmd+C | Reload ignoring cache, view page source, copy page address |
| Shift+Cmd+] and Shift+Cmd+[ | Next and previous tab |
| Cmd+[ and Cmd+], Cmd+R | Back and forward, reload |
| Cmd+=, Cmd+-, Cmd+0 | Zoom |
| Cmd+S | Show or hide the sidebar |
| Option+Cmd+H | Sleep background tabs |

## Settings

Settings opens inside the window, over the page, from the gear at the left of the footer capsule or Cmd+comma. Sections are listed on the left: General (what opens at launch, default browser), Appearance (dark, light or system, default page zoom, smallest text size, new tab scene), Search, Tabs, Privacy, Site settings (every remembered permission, blocking exception and zoom, each removable), Downloads (ask where to save), Passwords and autofill, Extensions, Developer and About. Values are stored in the session database and apply to pages opened or reloaded afterwards.

| Section | Setting | Default |
|---|---|---|
| General | Search engine: DuckDuckGo, Google, Brave Search, Kagi, Bing | DuckDuckGo |
| General | New tab scene: pond, sharks or nothing | Pond |
| General | Animate the new tab scene | On |
| Privacy | Mode: Relaxed, Balanced or Private | Balanced |
| Privacy | Block trackers from fis's list, remove click-tracking parameters, upgrade known sites to HTTPS | On |
| Privacy | Clear History, Clear Website Data (both profiles, signs you out everywhere) | |
| Privacy | Harden private tabs with Lockdown Mode | On |
| Privacy | Global Privacy Control | On |
| Privacy | When fis quits: keep everything, clear history, or clear history and website data | Keep |
| Tabs | Hidden tabs: run normally, throttle timers, or suspend | Throttle |
| Tabs | Sleep background tabs after 15, 30 or 60 idle minutes | 30 minutes |
| Developer | Enable Web Inspector, run JavaScript, identify as Safari, or as Chrome or Firefox for broken sites | Off, on, Safari |

A sleeping tab keeps its history, scroll position and form text through WebKit's `interactionState`, for as long as fis stays open. Automatic sleep, and the sleep triggered by system memory pressure, skip tabs that are playing media or using the camera or microphone. Automatic sleep defaults to 30 minutes, because that is where fis saves memory: with eight sites all awake it used about twice the page memory of Safari in one measurement (see [docs/findings.md](findings.md)).

Identifying as Chrome or Firefox is a compatibility aid only. The engine is still WebKit, and a mismatched identity makes a browser easier to single out.

## Research

- [Fingerprinting: what a WKWebView browser can and cannot hide](research/fingerprinting.md). No public WebKit API controls canvas, WebGL, audio, fonts, screen size or time zone, so fis does not claim to hide them. Balanced and Private add a script that makes canvas, WebGL and audio read-backs differ per site and per launch (see Privacy defaults).
- [Memory: public knobs and a measurement of the running app](research/memory.md). In one sample the shell used 53 MB and five web content processes 581 MB, so the gains are in sleeping and throttling pages.

**Developer.** With Web Inspector on, right-click a page and choose Inspect Element, or attach from Safari's Develop menu. The in-app inspector is switched on through WebKit's `developerExtrasEnabled` preference key, which is not public API and is touched only when this setting is on. The Develop menu has View Page Source, Reload Ignoring Cache and Copy Page Address.

## Privacy modes

A mode sets several switches at once. You can still change any switch afterwards.

| Mode | Blocking | Link cleaning | Fingerprint masking | What is blocked |
|---|---|---|---|---|
| Relaxed | Off | Off | Off | Built-in lists only if you turn blocking on |
| Balanced | On | On | Canvas, WebGL, audio, plugins, processor count | Ads, trackers, fingerprinters and miners, Meta on other sites |
| Private | On | On | The same, plus UTC time zone and a standard screen size | Balanced plus all social trackers and a wider fingerprinting list |

Lockdown Mode is on in private tabs in Balanced and Private. Settings can turn it on in every tab. Private no longer does that by itself: Lockdown Mode removes WebGL and audio, which leaves too few values to randomise, and a browser in Lockdown Mode is a rare thing that sites can recognise.

What fis still lacks is listed in [docs/privacy-gaps.md](privacy-gaps.md). How it stands against the CISA and Optery browser guidance, item by item, is in [docs/guidance.md](guidance.md). What it still needs to be a mature browser is in [docs/roadmap.md](roadmap.md).

## Privacy defaults

![fis in Private mode running EFF's Cover Your Tracks test](images/privacy-test.gif)

This is EFF's Cover Your Tracks test run in fis on 1 December 2026, in Private mode. It reports that fis blocks tracking ads and invisible trackers and that the browser has a randomized fingerprint. Before fingerprint masking the same test said the fingerprint was unique. [How the test decides, and what the result does and does not mean](research/cover-your-tracks.md). The pictures of fis are real captures. The cursor, the typing and the camera moves are added afterwards by `scripts/film.swift`, the way a screen recorder's editor would, and there is [an MP4 of the same clip](images/privacy-test.mp4).

- WebKit's own tracking prevention and storage partitioning, as far as WKWebView applies them. Which of Safari's protections reach an embedded view is not documented, and we have not measured it.
- Private tabs run in Lockdown Mode by default, which turns off web fonts, WebGL and other features sites measure. A setting turns this off.
- Motion sensors are asked for per request, like the camera.
- Sound does not start without a click.
- Global Privacy Control is sent: `Sec-GPC: 1` on navigations fis starts, and `navigator.globalPrivacyControl` for pages. Do Not Track is not sent.
- Third-party cookies were blocked in a loopback measurement (`scripts/privacycheck.py`).
- "When fis quits" can clear history, or history and website data, every time.
- **Fingerprint masking.** In Balanced and Private, a script runs in every frame before the page's own code. It flips the lowest bit of a few pixels in anything read back from a canvas or a WebGL buffer, nudges a few audio samples, reports a processor count of 8 and a different plugin file name, and names the same Safari version as the system, gives the same graphics card name on every Mac, and makes the replaced functions print as native ones. The changes are keyed to the site and to a random value made at launch and never stored, so they hold still within one site and differ between sites. Private also reports UTC as the time zone, 1440 by 900 (or 1920 by 1080 for a larger window) as the screen, US English as the language in headers and on pages, and one microphone and one camera until a site is allowed to use them. On a local test page two sites got different canvas, WebGL, audio and plugin hashes in the same launch. Limits: fonts and language are not changed, CSS media queries still see the real screen, code running in a worker is not covered, and a script that looks hard enough can tell the functions were replaced. In Private, times on pages show in UTC. Relaxed leaves it all off. `experiments/shell/fingerprint.html` shows the values.
- **Meta, fingerprinters and miners.** A rule set blocks Meta's domains (Facebook, Instagram, WhatsApp, Threads and their content servers) on every site that is not Meta's own, so embedded pixels, Like buttons and login widgets cannot report where you browse. Disconnect's lists of fingerprinting and cryptomining companies (CC BY-NC-SA 4.0) are blocked the same way. In a measurement from a third-party page, Meta's tracking script and pixel, an Instagram embed, the FingerprintJS library, Google Analytics and DoubleClick were all blocked while a normal site loaded. Signing in with Facebook on other sites, and embedded Facebook or Instagram posts, stop working; turn blocking off for that site when you need them.
- **Community blocklists.** fis downloads EasyList, EasyPrivacy and Peter Lowe's list from their publishers, converts them with Brave's `adblock-rust`, and WebKit compiles and applies them: about 136,000 rules, including some 24,500 that hide ad boxes. They are fetched at first launch and again when a week old, in a cookie-less session, and are not bundled, so each keeps its own licence (EasyList and EasyPrivacy: GPL-3.0 or CC BY-SA 3.0; Peter Lowe's: McRae GPL or CC BY-SA 4.0). In a loopback measurement, requests matching list rules were blocked for both the visited site and a third party, and an element EasyList hides was hidden.
- A starter list of 52 advertising and analytics hosts in `src/privacy.rs` covers the time before the first download.
- Click-tracking parameters such as `utm_*`, `fbclid` and `gclid` are removed from links you follow.
- Known hosts are upgraded to HTTPS. Plain HTTP is refused except for loopback development servers.
- Fraudulent-site warnings on. Pages cannot open windows without a click.
- Camera and microphone are asked for on every request and never remembered.
- No account and no telemetry. The shell's only own network requests are site icons and the blocklist downloads.

## Extensions and password managers

fis hosts WebExtensions through WebKit's public `WKWebExtensionController`. Each login profile has its own controller bound to that profile's website store, so an extension keeps separate storage in Personal and Work. Installing shows the permissions and sites the extension asks for. Later requests for more access prompt again.

Checked with the bundled fixture `experiments/extension/vault`, a small password filler: its content script adds a button beside password fields, the button messages the background service worker, the worker reads `storage.local`, and the toolbar popup opens.

**Bitwarden 2026.11.0 (Firefox build) loads.** [Its popup renders in fis](images/bitwarden.jpg), the background page runs at about 1% CPU, and its storage origin is stable across launches. Signing in, saving and filling a login have not been tried, because that needs a real account. To install it yourself, download `bit-dist-firefox-<version>.zip` from the Bitwarden `clients` releases on GitHub and pick it with **Add Extension…**.

**1Password 8.12.46.29 (Firefox build from Mozilla Add-ons) loads.** Its background page finishes starting, the toolbar button reaches it, and it opens its onboarding page in a tab. Signing in and filling have not been tried. Its desktop-app connection is refused, so it runs standalone: no Touch ID unlock and no shared lock state with the 1Password app. To install it, download the `.xpi` from addons.mozilla.org and pick it with **Add Extension…**.

What the host does for password managers:

- **Safari identity.** Extension pages carry the same Safari user agent as ordinary pages. Both extensions pick their code path from it.
- **Fixed origin.** Each extension gets a stable private origin, so IndexedDB and open extension pages survive a relaunch. A restored extension tab reloads once its extension has loaded.
- **Missing APIs (`src/shim.js`).** WebKit has no `notifications`, `idle`, `management`, `privacy`, `downloads` or `cookies` namespaces, and leaves out some events such as `webNavigation.onCreatedNavigationTarget`. Extensions built for Firefox touch them while starting and crash. The shim supplies inert stand-ins: events never fire and calls resolve with nothing. So extension notifications do not appear and privacy settings cannot be changed by an extension. Gaps on existing namespaces are filled on `chrome` only. `browser` must stay WebKit's own object or background pages stop receiving events.
- **Companion apps.** fis answers the messages Bitwarden's Safari path depends on: its vault-timeout heartbeat (`sleep`), `copyToClipboard`, `readFromClipboard` and `showPopover`. Without the heartbeat the background page spins a full core. Port connections to a desktop app are refused at once so the extension falls back to standalone mode. Nothing is passed to another app.
- **Windows.** An extension that asks for its own window gets tabs in the profile's window.

Proton Pass and Dashlane are untested. Extensions sold only through the Mac App Store as Safari app extensions cannot be picked from the folder chooser.

Compatibility switches, all read at launch:

| Variable | Effect |
|---|---|
| `FIS_DEBUG=1` | Trace host calls, and echo extension page logs and tab, window and toolbar API calls to stderr |
| `FIS_DEBUG_ACTION=<n>` | Press the nth extension button 5 and 12 seconds after launch |
| `FIS_DEBUG_OPEN=<n>:<path>` | Load one of the nth extension's pages off screen and print its errors |
| `FIS_DEBUG_EVAL=<js>` | Run an expression in that page |
| `FIS_DEBUG_TAB=<seconds>` | Print the active tab's text after that long |
| `FIS_NO_SHIM=1`, `FIS_NO_WRAP=1` | Disable the shim, or only its `chrome` wrapper |

Not built yet: per-site exceptions, a permissions panel, a downloads list, tab reordering, dragging tabs between windows, split view, nested folders, themes, sync and AI.

## Run

Open **target/fis.app** in Finder, or run the following from this directory.

```sh
scripts/build.sh
open "target/fis.app"
```

Sleeping a tab releases its page, so unsaved edits in it can be lost. Closing the window quits the application. Reopening it restores the tab list and loads only the selected page. Test profiles in scripts use fresh UUIDs independent of the Personal and Work profiles.

## Results and decisions

- [Phase 0 findings and performance](findings.md)
- [Architecture decisions and Phase 1 recommendation](decisions.md)
- [Website, protocol and extension matrix](compatibility.md)
- [Privacy threat model and dependency audit](security.md)
- [Prioritized backlog with acceptance tests](backlog.md)
- [Raw measurements and test transcripts](../results/)

## Reproduce

Use an Apple Silicon Mac, Xcode tools, Rust with Edition 2024 support and Python 3.11+. The GPUI experiment also needs Apple's Metal Toolchain. The runtime uses system SQLite and system WebKit. Application compilation is separate from downloads for the experiments. Use the locked Cargo graphs.

```sh
cargo test --locked
cargo clippy --locked -- -D warnings
scripts/build.sh
bundle="target/fis.app"
bin="$bundle/Contents/MacOS/fis"
python3 scripts/probe.py "$bin"
python3 scripts/probe.py "$bin" --relaunches 100
python3 scripts/probe.py "$bin" --quick-quit
python3 scripts/probe.py "$bin" --immediate
python3 scripts/oauth.py "$bin"
python3 scripts/probe.py "$bin" --capabilities
"$bin" --site-smoke
python3 scripts/extension.py
python3 scripts/bench.py "$bundle"
python3 scripts/bench.py "$bundle" --idle
python3 scripts/bench.py "$bundle" 120
python3 scripts/compare.py
python3 scripts/summarize.py results/churn.txt
```

The rapid-quit, RTC and site smoke commands can exit with a failing assertion. Their transcripts preserve the failure. The benchmark allocates a distinct profile, reopens a disposable 100-row SQLite file and reads macOS resource coalitions with noninteractive sudo for powermetrics. The optional second number is the duration in seconds of additional reload/unload cycles. Use 86400 on a dedicated endurance machine. Run performance tests sequentially with a fixed bundle, power mode and display. The Chrome-family harness creates temporary profiles. Safari requires an enabled WebDriver session. No personal browser session is imported.

```sh
cargo run --locked --manifest-path experiments/filters/Cargo.toml > /tmp/translated-lab-rules.json
diff -u src/rules.json /tmp/translated-lab-rules.json
cargo run --locked --manifest-path experiments/gpui/Cargo.toml -- --smoke
python3 scripts/audit.py
scripts/host.sh
```

## Storage and release

The local bundle is ad-hoc signed with hardened runtime and App Sandbox. Its metadata file is session.sqlite3 beneath Library/Application Support/fis inside its sandbox container. WebKit owns website data in identified data stores. Rules, profile settings and tab selection require no browser account. The experiments intentionally leave their disposable persistent profile stores for inspection.

Developer ID distribution requires a signing identity, notarization credentials and the separate packaging script. Sparkle update integration and a public release are pending. fis is a research name. No trademark search or public branding decision has been made.

**Update experiment.** scripts/update.py uses the official sign_update executable under target/sparkle-2.10.1/bin and the ZIP under dist. To reproduce on another Mac, download Sparkle-2.10.1.tar.xz from the official GitHub 2.10.1 release, verify SHA-256 1a856d2a9edb8e628de88121d7be04cf0e2167f8641650b78fca00b14244cf27, and extract the distribution at that location. Package the built app with ditto -c -k --keepParent. Run the script from the project root. The test signs an archive, serves it only on loopback and checks the effect of tampering.
