# fis against published browser privacy guidance

Two guides were read on 2026-12-01 and every recommendation in them is listed here with
what fis does about it. "Measured" points at `results/privacy-check.txt`, produced by
`scripts/privacycheck.py` on loopback test sites.

- Optery, "Web Browsing Privacy: Everything You Need to Know":
  https://www.optery.com/web-browsing-privacy-everything-you-need-to-know-2022/
- CISA, "Tips to Stay Safe while Surfing the Web, Part 1: Web Browser Settings":
  https://www.cisa.gov/resources-tools/training/tips-stay-safe-while-surfing-web-part-1-web-browser-settings

Parts of the Optery page promote products. Those are listed as the author's suggestions.

## CISA

| Recommendation | fis | Status |
|---|---|---|
| Keep the browser up to date | The engine is system WebKit, so it is patched by macOS updates. The fis shell has no updater | Partly. Shell updates are missing |
| Turn on automatic updates | Not built. Sparkle is planned | Missing |
| Restart and close the browser regularly | Nothing stops this. Quitting restores tabs lazily on the next launch | Done |
| Use multifactor authentication on a browser account | fis has no account | Not applicable |
| Turn off ad personalisation | fis has no ads, no telemetry and no personalisation | Not applicable |
| Block third-party cookies | A third-party frame could not set or read a cookie | Done, measured on loopback |
| Clear cookies already stored | Settings, Clear Website Data. "When fis quits" can do it every time | Done |
| Deny location, camera and microphone unless needed | Camera, microphone and motion sensors ask on every request and are never remembered. fis has no location or notification permission, so pages cannot get either | Done. A per-site list is missing |
| Vet extensions before installing | Installing shows the permissions and sites an extension asks for. Extensions never run in private tabs | Done. Per-site grants are missing |
| Block ads and malicious pop-ups | EasyList, EasyPrivacy and Peter Lowe's list, about 136,000 rules. Pages cannot open windows without a click | Done, measured on loopback |

## Optery

| Recommendation | fis | Status |
|---|---|---|
| Do not rely on private mode for anonymity | The README and the privacy gaps list say so plainly | Done |
| Block ads and trackers by default, as Brave does | EasyList, EasyPrivacy and Peter Lowe's list, on by default | Done, measured on loopback |
| Tracking protection with Standard, Strict and Custom levels, as Firefox has | Relaxed, Balanced and Private modes, and each switch can be changed on its own | Done |
| Block cross-site cookies | Measured blocked for a third-party frame | Done, measured on loopback |
| Block fingerprinting and cryptomining | Lockdown Mode in private tabs, or in every tab in Private mode. No dedicated list | Partly. See the gaps list |
| Delete cookies and history on exit | "When fis quits": keep everything, clear history, or clear history and website data | Done |
| Mask your IP address, as Tor does | Not possible from the shell | Missing |
| A built-in encrypted proxy | Not built | Missing |
| Sync bookmarks and settings | Not built | Missing |
| Use a privacy-focused search engine | DuckDuckGo is the default. Brave Search and Kagi are choices | Done |
| Private window | Shift+Cmd+N, in memory only | Done |
| Send Do Not Track | Not sent, on purpose. Safari removed it because few sites honour it and the extra header helps tell browsers apart. fis sends Global Privacy Control instead, which has legal weight in some places | Replaced, measured |
| Prevent cross-site tracking | WebKit's own prevention, plus link cleaning and the tracker list | Done. Extent in an embedded view is unverified beyond the cookie test |
| Clear browsing data, with a choice of what | Clear History and Clear Website Data are separate. No time range | Partly |
| Use a VPN | Outside the browser | For you |
| Cookie AutoDelete: clear on close, keep chosen sites | Clear on quit is all or nothing. No keep list | Partly |
| NoScript: block scripts by default | A global JavaScript switch in Developer settings. No per-site rules | Partly |
| Privacy Badger and uBlock Origin: block trackers and ads | The same community lists uBlock Origin starts from, applied natively. No per-page off switch, and no dynamic rules. The extensions themselves are untested in fis | Mostly |
| HTTPS Everywhere: force HTTPS | Known sites are upgraded and plain HTTP is refused except for loopback | Done |
| Remove yourself from data brokers | Outside the browser | For you |
| Single sign-on, two-step verification | Outside the browser | For you |
| Use a password manager | Bitwarden and 1Password load. Sign-in and autofill with them are untested | Partly |

## What the measurement showed

From `results/privacy-check.txt`, with 127.0.0.1 as the site visited and localhost as a
third party embedded in a frame:

- The top-level request carried `Sec-GPC: 1`, and pages saw `navigator.globalPrivacyControl`
  as true. The header is added only to navigations fis starts itself. Requests a page
  makes on its own do not carry it.
- The third-party frame set a cookie and read back nothing, on the first visit and on a
  second one. Third-party cookies were blocked.
- The third-party frame's localStorage was still there on the second visit to the same
  site. That is consistent with storage partitioned by the visiting site, but this test
  used one visiting site only, so partitioning across sites is not shown.

- Requests matching generic list rules (`.php?ad=` from EasyList, `-click-tracker.` and
  `&t=pageview&` from EasyPrivacy) never reached either server, while a control image
  reached both. An element with a class EasyList hides had `display: none`.

This is one test on loopback addresses. WebKit may treat real domains differently.
