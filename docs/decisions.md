# Phase 1 architecture decisions

## 001 · Put the browser controls in AppKit

Use objc2 for the macOS shell and system WKWebView on the main thread. AppKit owns the controls, URL entry, window and responder chain. Put profile selection, session persistence and lifecycle policy behind narrow Rust interfaces. The experiment uses one Cargo binary with modules. A separate crate per feature would add build and review work before there are stable boundaries.

Wry demonstrates a cross-platform WebKit hosting alternative and is dual licensed under Apache-2.0/MIT. GPUI provides a GPU-rendered shell and ties its contribution process to Zed. Its host-view experiment lives outside the release graph. The deciding test is whether a palette can overlay live web content while preserving focus, VoiceOver and normal key equivalents. Window creation alone cannot answer it. No competitor implementation was copied. [Wry](https://github.com/tauri-apps/wry) · [GPUI](https://www.gpui.rs/)

## 002 · Persist profile identity independently of tabs

A stable UUID selects a WKWebsiteDataStore before the WKWebView is created. Closing a view releases the page. A separate Rust-owned SQLite table carries restoration metadata. The local authentication fixture validates first-party HttpOnly cookie behavior through server responses. The immediate-exit failure makes quit timing a release gate. Leave lifetime and expiry decisions with WebKit and the site. [Apple website data stores](https://developer.apple.com/documentation/webkit/wkwebsitedatastore)

Phase 1 needs a serial database worker, transactional updates for related state and a durable selected-tab identifier per window. This prototype writes synchronously and has one window. Its resume URL keeps the query and drops the fragment. The first prototype dropped both, which lost search results and video pages whenever a tab slept. Fragments are still removed because implicit-flow tokens travel there. A sensitive value in a path or query can still reach SQLite. Make the policy explicit before collecting history.

## 003 · Release a page only when its loss is acceptable

Keep only the visible tab alive on launch. Explicitly unloading background pages detaches views and releases Rust ownership. WebKit can retain pooled processes. Measure the whole browser coalition after a settling interval. Treat public interactionState as an optional navigation aid. The DOM, JavaScript heap and unsaved forms need independent protection. The prototype surfaces memory pressure and leaves unloading under user control. Phase 1 needs activity, pin and dirty-state tests before enabling automatic eviction. [WKWebView](https://developer.apple.com/documentation/webkit/wkwebview)

## 004 · Compile rules before the first page load

Use an offline adblock-rust translation tool for the original test filters. Include the resulting JSON at build time. WebKit compiles the list and attaches it to each new configuration. Rules failing to compile stop startup. The two input rules cover the experiment only. Validate list licensing, conversion coverage, exceptions, false positives, maximum list sizes and atomic rollback before adding production subscriptions. WKURLSchemeHandler cannot replace WebKit's HTTP/S loader. A Rust HTTP client or resolver would govern only requests issued by Rust. [Brave adblock-rust](https://github.com/brave/adblock-rust) · [WKContentRuleListStore](https://developer.apple.com/documentation/webkit/wkcontentruleliststore)

## 005 · Keep the engine decision provisional

WebKit offers a public WebExtension controller from macOS 15.4 and independent persistent data stores. A successful loopback content script establishes one extension capability. Password-manager integration, native messaging, OAuth popups, provider sign-in policies and licensed media each have different requirements. Phase 1 can proceed on workspace and restore infrastructure while these gates are evaluated. A failing requirement that needs engine-level modification reopens the engine decision. [WKWebExtensionController](https://developer.apple.com/documentation/webkit/wkwebextensioncontroller)

## 006 · Keep AI outside the browser process

The prototype has no provider, model loader, agent worker or page-to-native scripting bridge. A future helper starts only after opt-in. Bind each read grant to the profile, origin, document and purpose. Require a separate native confirmation tied to the exact destination, payload and expiry before consequential writes. Store any eventual provider key in Keychain. Exclude private profiles from the interface. The release graph currently contains no model networking client.

**GPUI experiment outcome.** The separately compiled GPUI 0.2.2 prototype acquired its AppKit host NSView through a raw-window-handle borrow, attached WKWebView, loaded a local input fixture, and verified that the view had a window and the expected document title. It required installing Apple's optional Metal Toolchain 17F109 on the development Mac. This establishes basic composition. Cross-layer keyboard shortcuts, overlay stacking, accessibility equivalence and power remain open in GPUI. The corresponding AppKit experiment tests native responder transfer and hit-testing a button above WKWebView. Keep direct AppKit for Phase 1.
