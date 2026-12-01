# Privacy we do not have yet

This is the honest list. Each line says what is missing and why. "Engine" means it cannot
be done with public WebKit API from outside the engine. Sources and header checks are in
[research/fingerprinting.md](research/fingerprinting.md).

## Fingerprinting

| Gap | Why | What would close it |
|---|---|---|
| Canvas, WebGL and audio readback are not randomised or blocked outside Lockdown Mode | Engine | A hardened engine, or accepting Lockdown Mode's breakage in every tab (Private mode does this) |
| Installed fonts are visible to pages | Engine | Lockdown Mode limits web fonts only; a uniform font set needs engine changes |
| Screen and window size are exact | Not built | Snapping the content area to fixed steps. Unproven benefit, so not done |
| Time zone, language and hardware concurrency are real | Engine | Nothing public. Script spoofing would make the browser easier to single out |
| The user agent says Safari on macOS and cannot be frozen | Partly engine | Nothing to add. The Chrome and Firefox identities are for broken sites and hurt privacy |
| Protection against known fingerprinting scripts is only what EasyPrivacy lists | Partly built | A dedicated fingerprinting list, and a way to measure coverage |
| We do not know whether Safari's tracking and fingerprinting protections reach an embedded view | Unverified | A measurement on a fingerprinting test page in fis and in Safari, side by side |

## Network

| Gap | Why | What would close it |
|---|---|---|
| Your IP address is visible to every site | Not built | A per-profile proxy through `WKWebsiteDataStore.proxyConfigurations`, or a VPN outside fis |
| DNS uses the system resolver, with no DNS over HTTPS of our own | Engine | System-wide encrypted DNS, set in macOS |
| No Tor-style circuit isolation | Engine | Out of scope for a WebKit shell |
| Plain HTTP to loopback is allowed and other HTTP is refused, but there is no HTTPS-only error page with a bypass | Not built | A strict mode that still allows local servers |
| Site logos are fetched by the shell, before a favourite is first visited, and DuckDuckGo's icon service is asked when a site refuses | By design | Logos are always shown. Bundled or user-supplied icons would avoid the requests |
| Meta still sees you on Meta's own sites, and anything a site sends Meta from its servers | Inherent | Not signing in, and Meta's own off-site activity controls |
| Blocking a fingerprinting company's domains does not stop a site running its own fingerprinting code | Partly built | Canvas, WebGL, audio, plugins and processor count are randomised per site and launch in Balanced and Private, and Private reports UTC and a standard screen. Fonts, language, media queries and workers are not covered. See [research/cover-your-tracks.md](research/cover-your-tracks.md) |

## Storage and tracking

| Gap | Why | What would close it |
|---|---|---|
| No per-site cookie or storage controls, and no way to see what a site stored | Not built | A site data panel over `WKWebsiteDataStore` records |
| No third-party cookie switch of our own | Engine default only | A loopback test found third-party cookies blocked. There is no setting to allow them for one site |
| Third-party storage partitioning is not verified across sites | Unverified | A second visiting site in `scripts/privacycheck.py` |
| No Do Not Track header | By choice | fis sends Global Privacy Control instead. The header reaches only navigations fis starts |
| No updater for the fis shell | Not built | Sparkle, with signed updates |
| No "clear on quit" for chosen sites | Not built | Removing data records by site at quit |
| History is stored unencrypted in SQLite | Not built | An encrypted database, with the key in the Keychain |
| Session restore keeps addresses with their query strings | By design | A setting to drop queries, at the cost of losing searches when tabs sleep |
| There is no list or count of what was blocked on a page | Engine | WebKit gives no callback for blocked requests, so a count needs another approach |
| Blocking is all or nothing per site: no way to allow one blocked item | Not built | Per-rule exceptions |
| Rules adblock-rust cannot convert are dropped silently (about 3,000 EasyList lines, mostly scriptlets and procedural cosmetics) | Converter limit | Scriptlet support needs injected scripts, which fis avoids |
| Blocklist downloads tell the publishers your IP address weekly | By design | Relaxed mode turns blocking off. A mirror or bundled lists would avoid it |
| Link cleaning covers a fixed set of parameters, on followed links only | Not built | A maintained parameter list, applied to redirects and typed addresses too |
| No bounce-tracking or redirect-tracker protection of our own | Engine | Relies on whatever WebKit does for embedded views |

## Permissions and extensions

| Gap | Why | What would close it |
|---|---|---|
| Camera, microphone and motion are asked for each time and never remembered or listed | Not built | A per-site permissions panel |
| No location, notification or clipboard permission handling | Not built | Delegate support and the same panel |
| Extensions get every permission they request at install, across all sites | Not built | Per-site grants and an "ask on click" mode |
| Extensions can read the pages you visit in the profile they run in | Inherent | Review before installing. Private tabs never run extensions |
| Autofill cannot verify a payment form is genuine beyond the address shown | Inherent | It always names the site and asks first |

## Not private by nature

- A private tab hides nothing from the sites you visit, your network or your employer.
- Lockdown Mode reduces what sites can measure. It is not anonymity.
- Nothing here has been audited by anyone outside the project.
