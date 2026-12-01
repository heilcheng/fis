# Phase 0 findings · 30 November 2026

**Proceed with AppKit and system WebKit for Phase 1. Keep login durability and daily-driver compatibility as release gates.** The Rust app launches and composes native controls with a real renderer. Its two profile stores stay independent in the cookie fixture. Releasing background views can reclaim substantial memory. The rapid-quit test exposed a persistence failure that a successful ordinary sign-in test would have missed.

## What the prototype establishes

| Research question | Evidence | Status |
|---|---|---|
| ARM64 native Mac window? | Release Mach-O inspection, app window visibility, normal AppKit controls | Verified on this Mac |
| Mainstream sites? | GitHub, Wikipedia, Figma and Microsoft 365 finished with titles; YouTube timed out | Partial; landing pages only |
| Persistent sessions across restart? | Expiring HttpOnly fixture cookie survived three settled process pairs with retained stores. Immediate graceful quit lost it | Timing-dependent; gate open |
| Persistent sessions across view destruction? | Fresh view requested protected resource in same profile | Verified for fixture cookie |
| Independent profiles? | Second UUID received guest on the same URL without clearing either store | Verified for fixture cookie |
| Lazy restore of 100 tabs? | Reopened disk catalog, 100 picker items, one live WKWebView before the workload | Verified |
| Memory reclaimed after unload? | Release nine of ten views and compare macOS coalition members | Verified for local workload; timing varies |
| Native rules suppress tracker traffic? | Two original filter rules translated by adblock-rust; five allowed resource requests and zero blocked requests reached server | Verified for fixture |
| Native sidebar and rendering coexist? | Move first responder between entry and WKWebView; hit-test native overlay above content | Verified programmatically; VoiceOver pending |
| Passkeys and OAuth? | Local two-origin PKCE callback completed. Passkey interface present | Real provider accounts and a user-verified passkey assertion pending |
| Signed and notarized? | ARM64 ad-hoc signature, sandbox entitlements and hardened runtime verified | Local build passed. No valid Developer ID identity available for notarization |
| AI-disabled blank startup? | All seven macOS coalition members reported zero cumulative bytes sent and received after 12 idle seconds. No AI worker in the release graph | Verified for blank startup; broader browsing scenarios pending |

The standalone MV3 experiment executed a real site-scoped content script. The GPUI experiment displayed a loaded WebKit child in a GPUI window. Neither experiment is linked into the browser bundle. The WebRTC echo missed its deadline despite both peers gathering candidates. See [compatibility](compatibility.md), [architecture decisions](decisions.md) and [security review](security.md).

## Measured workload

Machine: M1 Max, 64 GiB, macOS 26.4. fis reopened 100 catalog entries, visited ten local pages, then performed 40 warm selections. Every page allocates and touches a 16 MiB typed array. The sampler associates the main process with its macOS resource coalition, combines initial and interval membership to include idle helpers, and reads each PID's physical-footprint ledger. A missing ledger is recorded as null. The Chrome-family comparator discovers descendants of a fresh profile process. Those attribution methods differ. Neither count represents private physical pages deduplicated across the whole operating system.

| Run | Ten live pages | After releasing nine | Observation |
|---|---:|---:|---|
| fis, churn run initial pair | 367.79 MiB | 128.97 MiB | All sampled members returned a ledger in both snapshots |
| fis, final UI verification | 369.51 MiB | 306.78 MiB observed | One post-unload member lacked a readable ledger; incomplete second total |
| Earlier harness with a long-lived autorelease pool | 366.85 MiB | 365.48 MiB | Harness retained temporary objects across events; excluded from performance estimate |
| Google Chrome | 529.98 MiB | — | All ten local fixtures signaled ready |
| Brave | 705.91 MiB | — | All ten local fixtures signaled ready |
| Safari | — | — | WebDriver refused the session with remote automation disabled |
| Microsoft Edge | — | — | Fresh profile did not load the ten fixtures before timeout |
| Orion | — | — | Absent from the application directories inspected |

The complete fis pair shows a reduction of **238.82 MiB (65%)**. WebKit can keep spare content processes, and footprint changes after the final Rust view reference drops. The earlier and final measurements illustrate that variation. These single-machine observations do not establish a general browser performance ranking.

In the final UI run, the window reported visible **631 ms** after entry into Rust main and **1,751 ms** after the Launch Services command started. The fixture setup, rule compilation and disk catalog preparation are included. The p95 of 40 warm selections was **4.96 ms** measured through the selection handler, including metadata and native UI updates. These are application events. First presented frame, physical keyboard latency, genuinely cold disk caches and the proposed 8 GB M1 Air targets need separate tests.

Apple's sampler reported 1.32% of one core and 1.57 energy-impact units/s for the ten-view browser coalition in that run. Its CPU rail estimate was 4.67 W for the **whole machine**. The native harness services the run loop periodically. The Chrome-family samples use a different interval and the host also ran other work. The data do not support a battery-life claim or a conclusion about the 1% steady-idle target. Collect a baseline, repeat randomized runs on a quiet machine and compare device energy over a sustained interval.

In a separate blank-window sample using the native run loop, the seven-member coalition reported 0.11% of one core and zero cumulative network bytes. This is a short, idle observation. See results/idle.txt.

The short churn experiment repeatedly recreates a ten-page set and unloads the background views. It records the live PIDs and their footprints at each interval. A 24-hour test on a dedicated machine remains a reliability gate. The raw corpus includes the immediate-exit failure, the incomplete YouTube load and the Safari WebDriver response.

## Reproduction and limits

Start with the commands in [README](../README.md). Primary evidence lives in results/churn.txt, results/final-native.txt, results/native-undrained.txt, results/browsers.txt and results/host.txt. A “live” count records owned WKWebView objects. WebKit process count and memory use are measured separately. Peak RSS of the shell is insufficient for this experiment.

The current browser is a research shell. Database calls and picker rebuilding still run on the UI thread. It does not restore in-page editor state, normalize fingerprints, manage private windows, ship a general extension host or implement an updater. The external distribution identity, commercial DRM license, real account approvals and separate test hardware are outstanding dependencies. Phase 1 work and acceptance criteria are in the [backlog](backlog.md).

During the two-minute churn run the first four post-cycle footprint sums were 127.65, 299.56, 124.01 and 356.03 MiB. All four samples had readable member ledgers. The fifth sample contained two unreadable members. That variability makes a two-endpoint leak estimate unreliable. The transcript includes every PID and a completion marker.

A separate endurance test issued one persistent HttpOnly cookie, allowed the writing process to settle, then launched 100 independent reader processes. All 100 read back the signed-in account in the original profile and guest in the second profile. The server recorded 203 control requests and zero blocked fixture requests. This exercises an established login. The rapid-quit failure for a newly issued cookie remains open. See results/100-relaunches.txt.

## Memory against Safari, after the redesign (2026-12-01)

Eight sites (The Verge, CNN, BBC News, Reddit, YouTube, a Wikipedia article, Hacker News,
The New York Times) were opened as eight tabs and left for about a minute and a half.
Memory is `footprint` summed over the helper processes that started for the run. Scripts:
`scripts/weigh.py` and `scripts/weigh-safari.py`. Raw output is in `results/weigh-*.txt`.
One run each, on an M1 Max with 64 GB, macOS 26.4.

| Browser and setup | Page processes | Page memory | Other helpers | App itself |
|---|---|---|---|---|
| Safari, the user's own profile | 9 | 840 MB | none new | 119 MB, all windows |
| fis, Relaxed, no extensions | 13 | 1,912 MB | 253 MB | 58 MB |
| fis, Balanced, no extensions | 14 | 1,510 MB | 412 MB | 56 MB |
| fis, Relaxed, three extensions | 17 | 2,133 MB | 133 MB | 124 MB |
| fis, Balanced, three extensions | 17 | 2,331 MB | 173 MB | 118 MB |

What this shows:

- With every tab awake, fis used about twice the page memory Safari did. fis is not
  lighter than Safari in this test.
- Blocking saved about 400 MB (21%) when no extensions were loaded.
- The three installed extensions (the test vault, Bitwarden, 1Password) run a background
  page in each profile and cost several hundred MB. With them loaded, the blocking saving
  did not show up in one run.
- CPU was near zero in every case once the pages settled.

What it does not show:

- Why Safari is lower. Safari may load or keep background tabs differently, and it ran
  with the user's own extensions and content blockers, which were not inspected.
- Run-to-run variation. Each setup was run once and the sites serve different ads each time.
- Energy use, which needs `powermetrics` and administrator rights.

The lever fis has is sleeping tabs. A slept tab costs nothing until it is opened again, so
background tabs now sleep after 30 minutes by default.
