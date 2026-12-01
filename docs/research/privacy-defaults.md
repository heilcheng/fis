# Default privacy protections compared

What each browser does out of the box, in normal windows on macOS, as of late 2026. I checked vendor documentation first and reputable reviews second. A dagger (†) marks a cell I could only confirm from secondary sources. Sources are listed at the end.

| | fis (Balanced) | Safari 26 | Chrome | Edge | Brave | Firefox |
|---|---|---|---|---|---|---|
| Third-party cookies blocked or partitioned | Yes, WebKit's tracking prevention, measured on loopback | Yes | No | Partly | Yes | Yes, partitioned |
| Known trackers blocked | Yes, EasyPrivacy and Peter Lowe's list | Partly | No | Yes | Yes | Partly, only in private windows |
| Ads blocked | Yes, EasyList | No | No | No | Yes | No |
| Fingerprinting | Randomised per site and per launch | Reduced entropy † | None | Blocks known fingerprinters | Randomised | Blocks known fingerprinters |
| Global Privacy Control sent | Yes | Not documented | No † | No † | Yes | Only in private windows |
| Tracking parameters removed from links | Yes | Only in Private Browsing | No | No | Yes | Only in Strict mode |
| HTTPS upgrade | Known sites | Partly † | Partly † | Partly † | Yes | Yes, HTTPS-First |
| Telemetry to the vendor | None | Some † | Yes † | Yes † | Some, opt-out | Yes † |

Password managers: Bitwarden's extension runs in fis. 1Password and Bitwarden both support Safari, Chrome, Edge, Brave and Firefox.

Sources:
- WebKit tracking prevention: https://webkit.org/tracking-prevention/
- Safari 26 fingerprinting (secondary): https://9to5mac.com/2025/07/29/with-ios-26-safari-will-counter-one-of-the-webs-most-invasive-tracking-methods/
- Safari link tracking protection (secondary): https://ppc.land/safari-26-tracking-changes-to-impact-marketing-measurement/
- Chrome third-party cookies: https://privacysandbox.google.com/blog/privacy-sandbox-next-steps
- Edge tracking prevention: https://support.microsoft.com/en-us/microsoft-edge/learn-about-tracking-prevention-in-microsoft-edge-5ac125e8-9b90-8d59-fa2c-7f2e9a44d869
- Brave: https://brave.com/privacy-features/
- Firefox protections matrix: https://firefox-source-docs.mozilla.org/toolkit/components/antitracking/anti-tracking/etp-matrix/index.html
- Firefox query stripping: https://firefox-source-docs.mozilla.org/toolkit/components/antitracking/anti-tracking/query-stripping/index.html
- Firefox HTTPS-First: https://www.mozilla.org/firefox/136.0/releasenotes
- 1Password browsers: https://support.1password.com/additional-browsers/
- Independent test suite: https://privacytests.org/

## Privacy-focused browsers

What four privacy-focused browsers do out of the box in normal windows, checked on 1 December 2026. I used vendor pages and the browsers' own config files. Cells say "unconfirmed" where I could not find an official statement, and I did not fill those from memory. Tor Browser is the one I am least sure about: the newest release I could find notes for was 15.0.x, so I could not confirm anything about 16.x, and its "no" for known trackers rests on no list-based blocker appearing in its documented features, not on a page that says so. "Uniform" means every user is made to look alike, as opposed to a per-site random value.

| | Mullvad Browser | LibreWolf | Tor Browser | DuckDuckGo (Mac) |
|---|---|---|---|---|
| Third-party cookies blocked or partitioned | Unconfirmed | Yes, strict ETP with dFPI partitioning | Unconfirmed | Yes, listed trackers plus WebKit's protection |
| Known trackers blocked | Yes, uBlock Origin default lists | Yes, uBlock Origin | No | Yes, list-based |
| Ads blocked | Yes, uBlock Origin default lists | Yes, uBlock Origin | No | Partly, tracking-based ads only |
| Fingerprinting | Uniform, resistFingerprinting plus letterboxing | Uniform, resistFingerprinting on (letterboxing off) | Uniform, letterboxing and a fixed user agent | Partly, listed fingerprinters and APIs only |
| Global Privacy Control sent | Unconfirmed | Yes | Unconfirmed | Yes, by JavaScript, header only for known sites |
| Tracking parameters removed from links | Yes, Adguard URL Tracking Protection list in uBlock Origin | Yes | Unconfirmed | Yes, on the first navigation request only |
| Telemetry to the vendor | None | None | None, per the older design document | Some, anonymous pixels and usage counts |

Notes. Mullvad's own page lists "Do Not Track is disabled" and does not mention GPC or cookie partitioning, so I left those unconfirmed. LibreWolf's config sets resistFingerprinting and GPC as default prefs and locks telemetry and the health report off. DuckDuckGo's help page says GPC is on by default and that its Mac protections differ from its other platforms, and its anonymous pixel page describes no opt-out.

Sources:
- Mullvad Browser hard facts: https://mullvad.net/en/browser/hard-facts
- LibreWolf config: https://codeberg.org/librewolf/settings/raw/branch/master/librewolf.cfg
- LibreWolf features: https://librewolf.net/docs/features/
- LibreWolf FAQ: https://librewolf.net/docs/faq/
- Tor Browser fingerprinting protections: https://support.torproject.org/tor-browser/features/fingerprinting-protections/
- Tor Browser design document (2019, telemetry section): https://2019.www.torproject.org/projects/torbrowser/design/
- Tor Browser 15.0 release: https://blog.torproject.org/new-release-tor-browser-150/
- DuckDuckGo web tracking protections: https://duckduckgo.com/duckduckgo-help-pages/privacy/web-tracking-protections
- DuckDuckGo GPC: https://duckduckgo.com/duckduckgo-help-pages/privacy/gpc
- DuckDuckGo anonymous usage measurement: https://duckduckgo.com/duckduckgo-help-pages/privacy/atb
- DuckDuckGo comparison: https://duckduckgo.com/compare-privacy
