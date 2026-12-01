# Threat model and audit

| Asset or boundary | Current control | Residual risk and release test |
|---|---|---|
| Untrusted website → host | System WebKit; App Sandbox and outbound client entitlement; native controls; no script message handlers on web pages. The one handler lives on the reading-mode view, which only shows text fis generated itself, and every message is checked for shape, size and colour | Audit all delegates, redirects, popup/permission prompts and externally opened schemes. Test same-document URL changes and trusted-origin display under full screen. |
| Personal → work cookies | Distinct persistent UUIDs set before view creation | Test storage APIs and service workers, logout in one profile, crash and rapid quit. Site session expiry is outside host control. |
| Saved tab metadata | App container, parameterized SQLite writes, WAL, stripped resume query and fragment | Plaintext paths and origins may be sensitive. FileVault and OS permissions matter. Design a separate nonpersistent private mode with zero catalog writes. |
| Discarded page | User invokes background unload; system pressure displays a notice | Unsaved forms, uploads, calls and media can be interrupted by explicit unload. Add per-tab exceptions and confirmation before automatic policy. |
| Extension → page | Standalone fixture grants the original script a loopback match | No third-party installer in the app. Test host permissions, revocation, cross-profile isolation and extension updates first. |
| App distribution | Ad-hoc signed local bundle with hardened runtime; strict codesign verification | Developer ID, notarization and updater verification remain external release gates. Reject an incorrectly signed update in a disposable install. |
| Malicious update or dependency | Locked Rust versions; reviewed direct dependencies and entitlement file; OSV snapshot | Run CI advisory scans and review build scripts, transitive changes, third-party notices and OS security updates before release. |
| Optional agent | No AI implementation or native IPC from ordinary pages | Add a separate helper, independent authorization and private-profile exclusions before any model integration. |

## Dependency findings

An initial query flagged RUSTSEC-2026-0459 for libsqlite3-sys 0.35.0. The release was rebuilt with rusqlite 0.43 and libsqlite3-sys 0.40. The repeat query returned zero advisory matches among 31 registry packages in the release lockfile. The OS-provided SQLite and WebKit have separate update channels. The GPUI and adblock translation experiments have independent lockfiles and are outside the shipped application. [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0459.html)

The release's direct interfaces are objc2 and its framework bindings for Rust/Objective-C calls, block2 for copied completion blocks, dispatch2 for memory-pressure events, and rusqlite for metadata. No secret was required for the fixture. There is no credential database, Keychain access group, browser account, telemetry SDK, updater or extension installer. License identifiers are recorded in results/licenses.tsv. A public distribution still needs a third-party notices review. No independent security audit has taken place.

## Verifying the local package

Run scripts/build.sh, then codesign --verify --deep --strict on the app. Inspect codesign --display --entitlements :- and otool -L on its executable. The app entitlements are sandbox, outbound networking, user-selected files (uploads) and the Downloads folder. Packaging specifies macOS 26 and the Cargo target is arm64. scripts/notarize.sh uses a Developer ID identity and existing notarytool Keychain profile supplied by the distributor. No submission or upload is part of the local build.

A blank-startup run recorded zero cumulative network bytes across seven coalition members, including WebKit Networking. To extend that test to ordinary browsing, capture the app and helper coalition in Instruments Network on a clean account, launch a blank page, restore local fixture tabs, and inspect destinations for ten minutes. Separate OS services from browser-initiated requests.

The same OSV query returned zero matches for 59 registry packages in the offline filter translator and matches for 15 package/version entries in the 709-package GPUI experiment lockfile. This includes target-specific packages and maintenance notices. Applicability and reachability require individual review before considering GPUI for distribution. See results/osv-filters.json and results/osv-gpui.json.

**Update delivery experiment.** Sparkle 2.10.1 verified a locally delivered ZIP of the ad-hoc-signed app, then rejected the same archive after the fixture appended seven bytes. An ephemeral Ed25519 seed stayed in process memory and was passed to the official tool over stdin. The public-distribution gate still requires a production public key pinned in the app, signed feed, sandbox-compatible installer integration, rollback testing and notarization. [Sparkle documentation](https://sparkle-project.org/documentation/)

## Code review, 1 December 2026

A read-only review of the whole shell against a browser checklist (address handling, address bar truthfulness, privileged pages, injected scripts, extensions, downloads, permissions, TLS and sign-in, SQL and data at rest, the shell's own network fetches, sandbox, debug surface, unsafe code, dependencies, updates). It was done by an AI reviewer working from the source, not by an independent auditor. No Critical or High problems were found. The sandbox is on, web pages have no script message handlers, typed input only accepts web addresses, and every SQL query uses bound parameters.

Fixed after the review:

| Problem | Fix |
|---|---|
| Autofill filled hidden and off-screen fields, so a page could collect more than the user saw | Only visible, on-screen fields are filled. Every fill, not just a card, now asks first, and nothing is filled if the page changed while the question was open |
| Private tabs left traces: remembered permissions, zoom levels, and icon lookups that named the site to DuckDuckGo | Private tabs neither read nor write remembered permissions or zoom, and fetch no icons |
| The shell fetched any address a page listed as its icon, including other servers and the local network | Only icons on the page's own site are fetched, at most four, never for a bare IP address |
| A page could hold the browser with an endless stream of alert or confirm dialogs | After three dialogs in twenty seconds, further ones are dismissed with a notice. Dialog text is capped |
| HTTP sign-in prompts showed the server's text as if it were fis's own | The server's text is quoted and shortened, and the prompt says when the request comes from a server other than the page in front |
| Debug switches (FIS_*) and measurement modes shipped in the normal build, so whoever controlled the launch environment could run code in an extension's pages | They exist only in builds made with `FIS_LAB=1 scripts/build.sh` |
| Extensions could send a tab to any kind of address | Only web addresses and the extension's own pages |
| Opening a local file or other non-web link from another app sent it to the search engine | Such links are ignored |
| Links like `https://bank.example@evil.example/` were followed | Links with a name before the @ are not opened |
| Clear History left zoom levels, permission answers and site icons behind, and deleted rows stayed in the database file | All of those are cleared, deleted rows are overwritten (`secure_delete`), and the write-ahead log is truncated |

Still open:

- Extensions still get everything they ask for when they are added, as in Chrome. The dialog now lists all of it and says plainly when an extension can read every site.
- Extensions added before 1 December 2026 keep their old, guessable origin, because a new one would lose their stored data. Removing and adding one again gives it a random origin.
- An extension that names itself Bitwarden and asks for the companion app can still set timers and write the clipboard.


The Downloads folder concern in the review does not apply: inside the container, `Downloads` is a link to the user's own Downloads folder.

Fixed on 1 December 2026, second round: a site's first download now asks (the answer can be remembered per site, never in private tabs); the address field shows the site's own domain bright and the rest dimmed, and keeps the current page's address until a new page commits; history drops `code`, `token`, `key`, `session` and similar parameters before saving an address.

Fixed on 1 December 2026, third round: remembered permissions are kept per origin (scheme, host and port) and per profile, and older answers for a bare host now apply to its https origin only; icon and blocklist downloads stop at their size limit while the body streams in, and a declared size over the limit is refused before any body is read; a page that goes full screen gets a notice naming its site for four seconds; saved tabs drop one-time codes and tokens from their addresses, as history does; quitting from the Dock, a logout or an Apple Event no longer makes the other windows forget their tabs.

Fixed on 1 December 2026, fourth round: the add-extension dialog lists every permission and site pattern in a scrolling list instead of cutting off after eight, and warns when the extension can read all sites; a newly added extension gets a random origin kept beside it, so pages cannot probe for it by name; the Bitwarden stand-in now also requires the extension's name to start with Bitwarden and its manifest to ask for the companion app, and reads the clipboard only while that extension's popup is open.
