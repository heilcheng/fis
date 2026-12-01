# fis memory and CPU with many tabs

Labels: [header] verified in the SDK header on this Mac (MacOSX26.5 SDK, host macOS 26.4); [measured] measured here with the command given; [docs] from the URL given; [unverified] not checked or only inferred.
Header directory: /Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk/System/Library/Frameworks/WebKit.framework/Headers

## 1. Measurement of the running app

Taken at 23:38 on 2026-11-30, about 5 minutes after the running fis launched. Nothing was killed, relaunched or driven. The number of open tabs was not recorded, so I cannot give a per-tab figure. [unverified]

Command: `footprint <pid>` (phys_footprint line), one call per pid. It worked without sudo for all eight pids. [measured]

| Process | pid | phys_footprint | peak | ps rss |
|---|---|---|---|---|
| fis (shell) | 42863 | 53 MB | 93 MB | 160 MiB |
| WebKit.Networking | 42881 | 9 MB | 13 MB | 27 MiB |
| WebKit.GPU | 42882 | 19 MB | 45 MB | 49 MiB |
| WebContent | 42883 | 62 MB | 188 MB | 239 MiB |
| WebContent | 42894 | 101 MB | 155 MB | 182 MiB |
| WebContent | 42895 | 100 MB | 154 MB | 181 MiB |
| WebContent | 42896 | 162 MB | 230 MB | 274 MiB |
| WebContent | 42897 | 156 MB | 241 MB | 265 MiB |

Totals [measured, arithmetic on the rows]: shell 53 MB; Networking plus GPU 28 MB; five WebContent processes 581 MB; all 662 MB. Web content is 88 percent of the footprint. CPU was 0.0 percent for the shell (`ps -o %cpu`, `top -l 2 -pid 42863`).

Notes. rss is far above footprint because rss counts shared and reclaimable pages; use footprint. [measured] The first WebContent (42883) shows 134 MB "Reclaimable" under WebKit malloc in `footprint 42883`, so freed-but-held memory is a real part of the cost. [measured]

Attribution. All eight have ppid 1 (WebKit XPC services are launched by launchd on behalf of the client), so parent pid does not work. `launchctl blame` says "ipc (mach)" for them, which names no owner. I attributed by start time (`ps -o lstart`): fis started 23:33:01, the helpers 23:33:02 to 23:33:03, with consecutive pids 42881 to 42897. Other WebKit helpers on the machine started hours earlier (pid 3543 at 21:40, 7739 at 21:51, 91167 at 21:07). Confidence is moderate to high but not proof; I did not get a responsible-pid or coalition listing without sudo. Pid 3543 (3.5 GB rss) is not fis's. The earlier docs/findings.md method (coalition membership) is stronger. [unverified as proof]

## 2. Public knobs

All header quotes are from the files named. "Binding" means objc2-web-kit 0.3.2 in ~/.cargo/registry/src/*/objc2-web-kit-0.3.2/src/generated, checked with grep. [measured] The crate feature flags (Cargo.toml, e.g. "WKPreferences", "WKWebView") must be on for each; WKPreferences and WKWebView are in the crate's feature list. fis's Cargo.toml lists only `objc2-web-kit = "0.3"` with its features, which I did not audit. [unverified]

| API | Availability [header] | What the header promises | Binding | Risk |
|---|---|---|---|---|
| WKPreferences.inactiveSchedulingPolicy (WKPreferences.h:99) | macos(14.0) | "Specify the scheduling policy for the web view when it is inactive and detached from the view hierarchy. Web views are not considered idle when playing media or loading web pages. A suspended web view will pause JavaScript execution and page layout." Enum doc: Suspend fully suspends when idle, Throttle CPU-throttles but does not suspend, None runs normally. The header states no default. | yes (WKPreferences.rs:169, setInactiveSchedulingPolicy) | Suspend freezes timers, websockets and notifications in background tabs. Applies to views "detached", see section 4. |
| WKWebView.setAllMediaPlaybackSuspended:completionHandler: (WKWebView.h:369) | macos(12.0) | Pauses media and "blocks all attempts by the page or the user to resume until ... called again with suspended set to false. ... should always be suspended and resumed in pairs." | yes | Unpaired calls leave media dead. |
| WKWebView.pauseAllMediaPlaybackWithCompletionHandler: (:360) | macos(12.0) | Pauses; page can restart with play() or resume(); user can use controls. | yes | Low. Page can undo it. |
| WKWebView.requestMediaPlaybackStateWithCompletionHandler: (:382) | macos(12.0) | Returns Playing, Paused, Suspended, or None if no media exists. | yes (WKWebView.rs:620) | Says media is playing, not that it is audible. Async. |
| WKWebView.cameraCaptureState, microphoneCaptureState (:391, :397) | macos(12.0) | KVO compliant WKMediaCaptureState. | yes | None. |
| WKWebView.closeAllMediaPresentationsWithCompletionHandler: (:354) | macos(12.0) | Closes picture in picture and fullscreen presentations. | yes | Would kill PiP the user wants. Call before sleeping only. |
| WKWebView.interactionState (:542) | macos(12.0) | "back-forward list, currently loaded page, scroll position, form data" retrievable and settable on another WKWebView. | yes (WKWebView.rs:860, getter returns Option AnyObject; setter exists) | Opaque object; persistence format not documented in the header. |
| WKWebViewConfiguration.suppressesIncrementalRendering (:132) | no macos macro shown | "suppresses content rendering until it is fully loaded into memory." Default NO. | yes | Slower perceived load; does not lower steady memory. [unverified] |
| WKWebViewConfiguration.mediaTypesRequiringUserActionForPlayback (:153) | macos(10.12) | Which media types need a user gesture to play. | yes | Blocks background autoplay; some sites break. Set to All stops autoplay at the source. |
| WKWebViewConfiguration.processPool (:110) | deprecated macos(10.10,12.0) | "Creating and using multiple instances of WKProcessPool no longer has any effect." WKProcessPool.h: each view gets its own process "until an implementation-defined process limit is reached; after that ... share". | exists, no effect | No control over process count. |
| WKWebsiteDataStore dataStoreForIdentifier: (:109), removeDataOfTypes:modifiedSince: (:82) | macos(14.0) / 10.11 | Per profile stores; data types include WKWebsiteDataTypeMemoryCache ("In-memory caches") and DiskCache. | yes | Removing MemoryCache from a live store may drop warm caches for all tabs of that profile. Whether it lowers WebContent footprint is [unverified]. |
| WKPreferences.textInteractionEnabled, elementFullscreenEnabled etc. | various | Feature toggles, no memory claim. | yes | Not relevant. |
| Page cache | no public property found | grep for pageCache/memory/battery/suspend in WKPreferences.h, WKWebViewConfiguration.h, WKWebView.h returned nothing relevant. | none | Not controllable publicly. |
| Memory pressure source (libdispatch, usr/include/dispatch/source.h:136, DISPATCH_SOURCE_TYPE_MEMORYPRESSURE) | public C API | Delivers system memory pressure events to the app process. | yes, dispatch2 0.3.1 has dispatch_source_memorypressure_flags_t | Fires for the system, not for one tab. Use as the trigger for sleeping, not as a cure. |

## 3. How WebKit behaves (docs)

- Apple defines the three policies as: none runs tasks normally, throttle limits processing without full suspension, suspend fully suspends. [docs] https://developer.apple.com/documentation/webkit/wkpreferences/inactiveschedulingpolicy-swift.enum.md (via search summary; the main doc page returned only a title).
- A WebKit bug says throttle and none could still cause process suspension until a March 2024 fix. [docs] https://bugs.webkit.org/show_bug.cgi?id=270609 . Fix status in 26.4 is [unverified].
- A WebKit bug says WebProcesses are suspended on macOS, and macOS does not run the memory pressure handler before suspension, unlike iOS. [docs] https://bugs.webkit.org/show_bug.cgi?id=281702 and https://bugs.webkit.org/show_bug.cgi?id=256332 (summaries from search, not read in full).
- WebKit's MemoryPressureHandler treats a process as active if it had a visible page in an active window in the last hour or plays audio. [docs] https://bugs.webkit.org/show_bug.cgi?id=169990 (search summary).
- WebKit proposed suspending processes for 30 minutes on critical pressure, disabled by default behind a pool config. [docs] https://bugs.webkit.org/show_bug.cgi?id=281702 ; shipped status [unverified], and it is not public API.
- Other browsers. Chrome discards on low system memory, in order: internal pages, tabs selected long ago, recent, apps, pinned, selected; it saves form content and scroll position and restores them on reactivation. [docs] https://developer.chrome.com/blog/tab-discarding . That page does not mention audio exemption. Firefox unloads one tab under a commit space threshold. [docs] https://addons.mozilla.org/addon/auto-tab-discard/ was in the same search; the Firefox preference claim came from a search snippet, [unverified]. Orion has manual suspend and automatic suspend in Low Power Mode. [docs] https://orionfeedback.org/d/3592-auto-suspend-tabs . Safari: only a user complaint that tabs stay loaded, no official statement found. [unverified] Arc: nothing found. [unverified]
- The Apple docs main page and webkit.org/blog/9640 returned 404 or title only, so I have no first-party text on the process model beyond the headers.

## 4. Where fis stands today

Read from src, not edited. `fn webview(` (main.rs:113) sets no scheduling policy, no media policy. `show` (main.rs:1331) hides the old view with setHidden(true) and keeps it as a subview. `sleep_idle` (panels.rs:228) removes any view older than the chosen minutes and calls `self.retire`; it keeps nothing of the page state and checks no media or form state. [measured by reading the files]

Important gap: the header says inactive "and detached from the view hierarchy". A hidden subview is still attached to the window. Whether setHidden alone gets the Suspend policy is [unverified]. I did not test it, because the running app must not be disturbed. Cheap test for the other engineer: build a variant that calls removeFromSuperview on background views and compare `footprint` and `%cpu` of a timer-heavy page.

## 5. Ranked changes

1. Set `config.preferences().setInactiveSchedulingPolicy(WKInactiveSchedulingPolicy::Suspend)` in `fn webview(` next to setElementFullscreenEnabled. Binding yes. [header] [unverified default]. Gain: CPU, not memory. Risk: background tabs stop timers; protect tabs per section 6.
2. On tab switch in `show`, call `old.removeFromSuperview()` instead of only setHidden(true) for the previous tab, re-add in `ensure` or `show` when selected. Makes the view "detached" so policy 1 applies. [header] for the wording; effect [unverified].
3. In `sleep_idle`, before releasing, capture `view.interactionState()` and store it with the tab row (in memory first); on wake pass it to `setInteractionState`. Gives back history, scroll and form data. [header] See section 6 for limits.
4. In `sleep_idle`, guard each candidate: call `requestMediaPlaybackStateWithCompletionHandler`, and skip if Playing; also skip if cameraCaptureState or microphoneCaptureState is not None. Do the release inside the completion block. [header]
5. Add a memory pressure source (dispatch2, DISPATCH_SOURCE_TYPE_MEMORYPRESSURE, warning and critical flags) that runs the same sleep routine on the oldest background tabs regardless of the idle timer, still honouring protections. [header for the C API]; behaviour [unverified].
6. Set `config.setMediaTypesRequiringUserActionForPlayback(All)` in `fn webview(` (or only for background loads) so restored or background pages cannot start media. [header] Risk: sites need a click to play; foreground playback after a user click is unaffected. [unverified]
7. On sleep, call `closeAllMediaPresentationsWithCompletionHandler` only if the tab is not protected, to avoid a PiP window holding a process alive. [header] Low value; do after 4.
8. Optionally, after sleeping a tab, call `removeDataOfTypes([WKWebsiteDataTypeMemoryCache], since epoch)` on that profile store to release in-memory caches. [header] for the API; effect on footprint [unverified], so measure before shipping.

I am not recommending WKProcessPool tricks: multiple pools "no longer have any effect" [header]. A process per tab until an unspecified limit is a platform fact, so the only way to free a web content process is to release every WKWebView that uses it, which fis already does. Spare process caching after release was seen in docs/findings.md. [docs: local]

## 6. Protecting tabs from automatic sleep

Audible or live media. Public API gives playback state, not audibility. Use `requestMediaPlaybackStateWithCompletionHandler` and treat Playing as protected. This also protects muted video, which is a conservative error. Do not treat Paused or Suspended as protected. Also protect when the capture state is not None, when the view `isLoading`, and when the tab is the visible one (already done via `active`). Because the state is async and has no KVO, poll at sleep time only; no need for a timer. Add a one-way retry: if a tab was protected, update its last_used so it is retried after the next full idle period. Do not call setAllMediaPlaybackSuspended for sleep: pairing risk, and the view is being released anyway.

Form edits. No public "dirty form" property exists. [header: none found] Add a WKUserScript at document start in `fn webview(` that listens to `input` and `change` events in the capture phase and posts a message through a WKScriptMessageHandler (public); mark the tab dirty. Sleep skips dirty tabs, or the user is warned. Reset dirty on navigation or submit. Exempt password fields from sending content; send only a boolean. The script costs a little CPU on typing and does not run if JavaScript is off in settings (`allowsContentJavaScript`, main.rs). This does not see edits in cross-origin iframes unless injected with forMainFrameOnly false. [unverified]

What interactionState restores. [header] says: back-forward list, currently loaded page, scroll position, form data. Nothing else is promised.
What it cannot restore (my inference, [unverified] unless noted):
- JavaScript heap, SPA in-memory state, unsaved rich text editor or canvas content.
- Media position and playback; WebSocket, WebRTC, service worker timers, in-flight uploads.
- Pages whose form data depends on JS-built DOM; reload re-runs scripts and the page may be server-different.
- Data on disk format: the header calls it an opaque `id`. Whether it archives with NSKeyedArchiver for storage across launches is not stated in the header. Test before persisting to SQLite.
- It must be set on a view before the first load; setting it triggers a restore load. [unverified]

## 7. Not verified

Per-tab memory (tab count unknown); whether hidden-but-attached views get Suspend; default inactiveSchedulingPolicy value; whether MemoryCache removal reduces footprint; process attribution beyond start-time matching; Apple documentation main pages; Safari and Arc discard behaviour.

## 8. Detaching background tabs (1 December 2026)

Since this date fis takes the page you leave out of the window (`removeFromSuperview`) instead of only hiding it, because WebKit's header says the inactive scheduling policy applies to a view that is "inactive and detached from the view hierarchy". Measured with `scripts/weigh.py`, eight sites awake, three extensions installed, same machine and session. `FIS_KEEP_ATTACHED=1` in a lab build restores the old behaviour for comparison.

| Mode | Attached | Detached, run 1 | Detached, run 2 |
|---|---|---|---|
| Relaxed | 3,153 MB, CPU 23.4% | 2,947 MB, CPU 19.0% | 2,948 MB, CPU 8.8% |
| Balanced | 2,696 MB, CPU 17.3% | 2,301 MB, CPU 7.1% | 2,466 MB, CPU 16.1% |

Detaching saves about 200 to 400 MB, nearly all of it in WebKit's helper processes other than web content (286 to 293 MB attached, 94 to 147 MB detached). Web content itself barely moves. CPU varies too much between runs to read anything into it; it is also far above the 0.1 to 0.2 percent measured on 30 November, which I put down to the sites serving different pages today, since the attached run is high as well. Raw output: `results/weigh-fis-attached.txt`, `results/weigh-fis-detached.txt`, `results/weigh-fis-detached2.txt`.

fis is still much heavier than Safari (840 MB for the same eight sites, without extensions). Sleeping tabs remains the main lever.
