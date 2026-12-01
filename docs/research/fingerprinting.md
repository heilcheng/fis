# Fingerprint reduction with public WebKit API

Scope: what fis can do against browser fingerprinting using only public WebKit and AppKit API on macOS 26, and what it cannot. Written 2026-11-30.

Labels on every claim:
- [header] verified in the SDK header on this Mac (`xcrun --show-sdk-path`, `WebKit.framework/Headers`, Xcode SDK for macOS 26.x).
- [docs] taken from a cited Apple or WebKit page (URL given).
- [unverified] I could not confirm it from a primary source. Treat as a lead, not a fact.
- [code] read in fis's own source on this Mac.

## 1. Public API that touches tracking or fingerprinting

I read WKWebViewConfiguration.h, WKPreferences.h, WKWebpagePreferences.h, WKWebsiteDataStore.h, WKHTTPCookieStore.h, WKUserContentController.h and WKContentWorld.h. There is no property named for tracking, fingerprinting, ITP, canvas, WebGL, fonts or screen anywhere in them. [header] The relevant items are below. "Rust" says whether objc2-web-kit 0.3.2 (the version in the cargo registry here) exposes it.

| Header line | Availability | Rust binding |
|---|---|---|
| `WKWebViewConfiguration`: `@property (nonatomic) BOOL upgradeKnownHostsToHTTPS` (default YES) | macos(11.3) [header] | `setUpgradeKnownHostsToHTTPS` yes. fis already calls it [code]. |
| `WKWebViewConfiguration`: `@property (nonatomic) BOOL limitsNavigationsToAppBoundDomains` | macos(11.0) [header] | `setLimitsNavigationsToAppBoundDomains` yes. Not useful for a general browser. |
| `WKWebViewConfiguration`: `@property (nullable, nonatomic, copy) NSString *applicationNameForUserAgent` | macos(10.11) [header] | yes. fis sets it [code]. |
| `WKWebView`: `customUserAgent` | macOS, in WKWebView.h | `setCustomUserAgent` yes. fis sets it [code]. I did not re-read its availability line. |
| `WKWebpagePreferences`: `@property (nonatomic, getter=isLockdownModeEnabled) BOOL lockdownModeEnabled` ("The default value depends on the system setting.") | macos(13.0) [header] | `isLockdownModeEnabled` and `setLockdownModeEnabled` yes. |
| `WKWebpagePreferences`: `@property (nonatomic) WKSecurityRestrictionMode securityRestrictionMode` (None, MaximizeCompatibility, Lockdown) | macos(26.5) [header] | No. grep for `SecurityRestriction` in the generated sources found nothing. Reachable only through `msg_send!`. |
| `WKWebpagePreferences`: `@property (nonatomic) WKWebpagePreferencesUpgradeToHTTPSPolicy preferredHTTPSNavigationPolicy` (KeepAsRequested, AutomaticFallbackToHTTP, UserMediatedFallbackToHTTP, ErrorOnFailure) | macos(15.2) [header] | `setPreferredHTTPSNavigationPolicy` yes. |
| `WKWebpagePreferences`: `allowsContentJavaScript` | macos(11.0) [header] | yes. fis uses it [code]. |
| `WKWebsiteDataStore`: `+ (WKWebsiteDataStore *)nonPersistentDataStore` ("no data will be written to the file system") | macos(10.11) [header] | yes. fis uses it for a private profile [code]. |
| `WKWebsiteDataStore`: `+ dataStoreForIdentifier:(NSUUID *)` | macos(14.0) [header] | yes. fis uses it [code]. |
| `WKWebsiteDataStore`: `@property (nullable, copy) NSArray<nw_proxy_config_t> *proxyConfigurations` | macos(14.0) [header] | Not generated. Needs `nw_proxy_config_t` from Network.framework through raw FFI. |
| `WKHTTPCookieStore`: `- (void)setCookiePolicy:(WKCookiePolicy)policy completionHandler:` (Allow, Disallow; "The default value is WKCookiePolicyAllow") | macos(14.0) [header] | yes, `setCookiePolicy_completionHandler` in WKHTTPCookieStore.rs (found by grep). |
| `WKWebsiteDataType*` constants incl. `WKWebsiteDataTypeHashSalt` ("Hash salt for deviceId") | macos(14.0) [header] | constants exist in WKWebsiteDataRecord.rs, not checked individually. |
| `WKPreferences`: `minimumFontSize`, `fraudulentWebsiteWarningEnabled` (macos 10.15), `siteSpecificQuirksModeEnabled` (macos 12.3) | [header] | yes. fis sets the fraud warning [code]. |
| `WKUserContentController`: `addContentRuleList:` | macos(10.13) [header] | yes. fis uses it [code]. |
| `WKUserContentController` user scripts, `WKContentWorld` (`pageWorld`, named client worlds) | [header] for the class; availability not re-read | yes. |
| `WKUIDelegate`: `requestMediaCapturePermissionForOrigin:...type:` and `requestDeviceOrientationAndMotionPermissionForOrigin:...`, with `WKPermissionDecision` Prompt, Grant, Deny | [header] | exposed on the delegate trait. Not checked in fis's delegate. |
| `WKWebViewConfiguration`: `mediaTypesRequiringUserActionForPlayback`, `suppressesIncrementalRendering`, `allowsAirPlayForMediaPlayback` | [header] | yes. Not fingerprint controls. |

Things I looked for and did not find in any of those headers: a canvas or audio noise switch, a WebGL renderer string control, a font allow-list, a screen-size or window-size override, a "hardware concurrency" override, a timezone or language override, an ITP on/off switch, a "network connection integrity" API, a per-site cookie partition API. [header] Absence from the seven headers I read is verified. I did not read every header in the framework.

## 2. What WKWebView apps get from the system

- ITP and its storage rules are described on WebKit's tracking prevention page. It lists third-party cookie blocking, partitioning of third-party LocalStorage and IndexedDB, a 24 hour cap on cookies set by script on link-decorated landings, and deletion of script-writable storage after 7 days without user interaction. [docs] https://webkit.org/tracking-prevention/
- The same page says it describes WebKit's shipping behaviour and does not say how an embedding app's web view is configured. [docs] https://webkit.org/tracking-prevention/
- Whether a third-party WKWebView app is subject to every ITP rule, including the 7 day cap and the Safari 26 fingerprinting-script protection, is not stated on any Apple or WebKit page I could fetch. [unverified] A secondary blog says ITP has run in WKWebView apps since iOS 14. [unverified] fis's README says WKWebView enables ITP by default; I could not verify that from primary sources, and for the Safari-only user settings below it should not claim more.
- Safari 26 "prevents known fingerprinting scripts from reliably accessing web APIs that may reveal device characteristics", naming screen dimensions, hardware concurrency, SpeechSynthesis voices, and, in the same section, 2D canvas and web audio readback. It also stops those scripts setting long-lived storage and reading query parameters and `document.referrer`. [docs] https://webkit.org/blog/17333/webkit-features-in-safari-26-0/ (Privacy section). The post says "known" scripts, so it is a list-based protection, not noise on every site.
- An independent Safari developer reports this protection is governed by Safari's "Prevent cross-site tracking" setting, applies only to a subset of scripts, and that he could not reproduce it. [unverified] https://lapcatsoftware.com/articles/2025/9/4.html (secondary, quoting an Apple engineer).
- Safari's user-facing "Advanced Tracking and Fingerprinting Protection" menu (Off, Private Browsing, All Browsing) is a Safari setting. I found no header property and no Apple page that lets a WKWebView opt in. [header] for the absence of an API in the seven headers. Whether the engine honours it inside other apps is [unverified].
- Lockdown Mode: `lockdownModeEnabled` is documented as defaulting to the system setting. [header] Setting it per navigation exists. The header says it "trades off performance and compatibility in favor of security". It is a security feature, not a fingerprint feature. I found no source claiming Lockdown reduces the fingerprint, though it removes features such as some fonts and JIT, which would itself make the fingerprint rarer. [unverified]
- WebKit's tracking page also lists anti-fingerprinting already shipping: permission for device motion and orientation, WebRTC camera and microphone fingerprinting prevention, fonts limited to web fonts and OS-bundled fonts, a user agent kept stable across minor updates, and Web Bluetooth, Battery Status and Device Memory not implemented. [docs] https://webkit.org/tracking-prevention/ The page says nothing about canvas, screen size or WKWebView.

## 3. Surface table

| Surface | What WebKit already does | What fis can add with public API | Not possible without engine changes |
|---|---|---|---|
| User agent | Keeps the string stable across minor updates [docs] https://webkit.org/tracking-prevention/. Exact string on macOS 26 not captured. [unverified] | `applicationNameForUserAgent` and `customUserAgent` [header]. Best use: leave the default so fis matches Safari. | `navigator.userAgentData`, `navigator.vendor`, `navigator.platform`, feature set, JS engine quirks and CSS support cannot be changed. They stay WebKit. |
| Canvas | Safari 26 limits 2D canvas readback for known fingerprinting scripts [docs] (webkit.org blog 17333). No documented noise for everyone. | A user script could wrap `toDataURL` and `getImageData`. See section 5 for why I advise against it. | Engine-level noise or a Tor-style extraction prompt. |
| WebGL | Nothing I could confirm from primary sources. [unverified] | `WKContentRuleList` can block known fingerprinting hosts. [header] A script that overrides `getParameter` is possible but see section 5. | Hiding or unifying the GPU vendor and renderer strings, extension list and limits. |
| Audio | Safari 26 limits web audio readback for known scripts [docs] (blog 17333). | Same limits as canvas. | Uniform audio output across machines. |
| Fonts | Fonts limited to web fonts and OS-bundled fonts [docs] https://webkit.org/tracking-prevention/ | Nothing in the headers. `minimumFontSize` changes rendering, and sites can read the effect, so it would add entropy. [header] for the property, reasoning mine. | A fixed font allow-list as Tor does. |
| Screen and window size | Safari 26 limits `screen` dimensions for known scripts [docs] (blog 17333). Page-visible `innerWidth` and `outerWidth` follow the real window. | fis can snap the window size to a few steps (AppKit `NSWindow` resize increments, `contentResizeIncrements`). This is a layout choice in AppKit, not WebKit. It is [unverified] that this helps in practice. | Letterboxing inside the page, and a fake `screen.width`, without an injected script. |
| Timezone and language | Not reduced. Pages read `Intl` and `navigator.languages`. [unverified] | Nothing in the seven headers. A script can override `Intl.DateTimeFormat`, which is detectable and inconsistent. | Real timezone and locale spoofing. |
| Hardware concurrency and device memory | Device Memory not implemented [docs] https://webkit.org/tracking-prevention/. Safari 26 limits `hardwareConcurrency` for known scripts [docs] (blog 17333). | Nothing. | A fixed core count for all pages. |
| Battery and sensors | Battery Status not implemented; motion and orientation need permission; camera and microphone fingerprinting via WebRTC prevented [docs] https://webkit.org/tracking-prevention/ | Implement the WKUIDelegate permission methods and answer `WKPermissionDecisionDeny` or Prompt. [header] | Nothing needed. |
| Storage and cookies | ITP, third-party cookie blocking, partitioned third-party storage, 7 day cap on script-writable storage [docs] https://webkit.org/tracking-prevention/ (app-embedding scope [unverified]). | `nonPersistentDataStore` for a private profile; per-profile `dataStoreForIdentifier`; `setCookiePolicy` to Disallow for a hardened profile; `WKContentRuleList` to block hosts [header]. | Per-site automatic container separation (Firefox containers style) beyond identifiers per profile. |
| IP address | Nothing. Network identity is visible to servers. | `WKWebsiteDataStore.proxyConfigurations` (macos 14) [header], through `nw_proxy_config_t`. fis can route one profile through a proxy it is given. A VPN or system-level setting is the only other option. | Hiding the IP without a proxy or VPN the user supplies. fis ships none. |

## 4. Mullvad Browser and Tor Browser, for comparison

Both are Firefox-based and aim for uniformity, meaning every user looks the same, which is a different goal from random noise.
- The Tor Browser design document prefers uniformity over randomization. Its stated reasons: uniform behaviour is easier to measure, partial randomization can look stable to naive trackers while remaining exploitable, convincing randomization of hardware or OS behaviour is unclear, and randomization adds cost and new side channels. [docs] https://2019.www.torproject.org/projects/torbrowser/design/ (read first 100,000 of 147,510 characters).
- Window size: fixed content-window sizes tied to desktop resolution, a cap of 1000 pixels per dimension, and `window.screen` reporting the content-window size. [docs] same page. Mullvad describes this as letterboxing. [unverified] beyond the vendor's own page, https://mullvad.net/en/browser/mullvad-browser
- Fonts: a predefined set limited by the `font.system.whitelist` preference. [docs] same Tor page.
- Canvas: prompt before returning image data, white image data without permission, never for third parties. [docs] same Tor page. Mullvad's pages describe canvas protection differently across sources, so I make no claim about Mullvad canvas behaviour. [unverified]
- The Tor document says it does not mimic other browsers and mainly tries to make Tor Browser users look alike. [docs] same page.
- None of these controls exist as public WKWebView API. fis cannot reach them. All of them are engine patches.

## 5. Script-injection spoofing

fis can inject a `WKUserScript` at document start in `WKContentWorld.pageWorld` and override `navigator`, `screen` or canvas methods. I advise against doing this for fingerprint reduction.

- Evidence. Vastel et al., "FP-Scanner: The Privacy Implications of Browser Fingerprint Inconsistencies", USENIX Security 2018, built a test suite that detects altered fingerprints through inconsistencies, and reports it can also recover original values such as the real browser or OS. [docs] https://www.usenix.org/system/files/conference/usenixsecurity18/sec18-vastel.pdf (abstract level only, via a search summary; I could not read the PDF body, so I cite no numbers). Their title states the privacy implication: an altered, inconsistent fingerprint can be more distinctive than the real one. The body-level claim of "more identifiable" I could not read myself. [unverified]
- Mechanism, from my own reasoning. A script override leaves traces: function `toString()` no longer shows `[native code]`, property descriptors move, prototype chains differ, and the override applies after any iframe or worker that was created before the script ran. A page only needs one unmodified path (a Worker, a fresh iframe, `OffscreenCanvas`) to see the true value next to the fake one. That mismatch is a stable, rare signal.
- Random noise is worse than a fixed value when the page can ask twice. Two canvas reads that differ identify a noise injector, which is a tiny population. The Tor document makes the same argument against partial randomization. [docs] Tor design page above.
- Concrete case in fis today. `src/settings.rs` offers "Chrome on macOS" and "Firefox on macOS" user agents [code]. With those set, the engine is still WebKit. A page can see `navigator.vendor` of "Apple Computer, Inc.", no `userAgentData` under a Chrome UA, and WebKit-only CSS and JS behaviour. I did not run a probe page, so the specific mismatches are [unverified], but the existence of an engine mismatch is certain from the architecture. Chrome and Firefox users are a larger crowd than "WebKit pretending", so the claim "this hides you" is false. The honest purpose of that setting is site compatibility.
- Content worlds do not change this. A script in `pageWorld` is visible to the page. A script in a separate client world cannot change what the page sees at all, so a client world is useless for spoofing. [header] describes worlds as namespaces; the consequence is my reading.
- Reasonable exception. Blocking known fingerprinting hosts with the content rule list reduces exposure without lying about values, and is how fis already works. [code]

## 6. Ranked changes for `fn webview(`

All go in `fn webview(` in `src/main.rs`, which builds the `WKWebViewConfiguration` [code]. I did not edit anything.

1. Leave the default user agent and make "fis (Safari)" the only option shown as private-friendly. Move the Chrome and Firefox entries under a compatibility label. API: `setApplicationNameForUserAgent` and `setCustomUserAgent`, already called near the end of `fn webview(`. Label [code]. Rationale: section 5.
2. Add `setPreferredHTTPSNavigationPolicy(UserMediatedFallbackToHTTP)` on `config.defaultWebpagePreferences()` next to `setAllowsContentJavaScript`. It tightens upgrades on top of `upgradeKnownHostsToHTTPS`. Label [header] (macos 15.2). Does not reduce fingerprint, reduces passive network exposure.
3. Implement `webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:` and the device orientation counterpart on the WKUIDelegate, answering Prompt or Deny for unknown origins. Not in `fn webview(` itself but wired by `setUIDelegate` there. Label [header].
4. For the private profile, keep `nonPersistentDataStore` and also call `config.websiteDataStore().httpCookieStore().setCookiePolicy_completionHandler(Disallow)` only if the user picks a "no cookies" mode. Label [header] (macos 14). The binding is `setCookiePolicy_completionHandler`.
5. Per-profile proxy: `WKWebsiteDataStore.proxyConfigurations` with an `nw_proxy_config_t` the user supplies in settings. Set it on the profile store before any page load, as the header asks. Needs raw FFI. Label [header]. fis must not claim it hides the IP unless the user configured a proxy.
6. Add a per-navigation hardened mode for sites the user marks as high risk: `defaultWebpagePreferences` or the navigation delegate's per-navigation preferences set `lockdownModeEnabled` (macos 13) [header], or on macOS 26.5 and later `securityRestrictionMode` (MaximizeCompatibility) through `msg_send!`, since the Rust binding lacks it [header]. This is hardening. Do not describe it as anonymity.
7. Snap new window and content sizes to a few fixed steps in AppKit (`NSWindow` frame and `contentResizeIncrements`) for the default window only. Label [unverified] for effect. This is AppKit, but it needs a place beside `fn webview(` where the frame is chosen.
8. Extend `src/privacy.rs` hosts with known fingerprinting-script hosts via the existing content rule list in `config.userContentController().addContentRuleList(rule)`. Label [header] for the API, [unverified] for any particular host list. Needs a source for the list, which I did not find.

## 7. Claims fis must not make

- That fis resists or blocks browser fingerprinting. It cannot change the canvas, WebGL, audio, font, GPU, core count or screen values the engine reports. [header] shows no such API.
- That fis gets Safari's "Advanced Tracking and Fingerprinting Protection" or Safari 26's fingerprinting-script protection because it uses WebKit. No primary source says embedding apps receive them. [unverified]
- That the Chrome or Firefox user agent options make you look like those browsers. The engine is WebKit. [code]
- That a spoofed or randomised value is safer than the real one. The research I could read argues the opposite. [docs] (Vastel et al., abstract).
- That fis hides your IP address, or that a private profile is anonymous. `nonPersistentDataStore` only avoids writing to disk. [header]
- That Lockdown Mode or `securityRestrictionMode` makes you anonymous or unlinkable. They are security hardening.
- That fis matches Tor Browser or Mullvad Browser. Their defences are engine patches with no WKWebView equivalent. [docs]
- That ITP is "enabled by default in WKWebView" with a date or version. I could not confirm that from Apple or WebKit. [unverified] The README line should be softened.
- That the Rust bindings expose everything above. `securityRestrictionMode` and `proxyConfigurations` are not generated in objc2-web-kit 0.3.2. [header] for the property, my grep for the binding.

## Not verified

- Whether WKWebView apps are bound by ITP's 7 day cap and by Safari 26 fingerprinting-script protection.
- Exact macOS 26 WKWebView default user agent string.
- Canvas, WebGL and audio noise behaviour in shipping WebKit. I found no primary source for noise, only the Safari 26 "known scripts" wording.
- Vastel et al. numbers (PDF body unreadable by my fetch tool).
- Mullvad Browser's canvas behaviour (sources disagree).
