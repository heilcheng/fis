# Compatibility matrix

Host under test: macOS 26.4 (25E5233c), ARM64, with macOS 26.5 SDK. Test status describes the operation in the second column. A landing-page observation establishes neither authenticated workflow support nor general Safari parity.

| Site, protocol or extension | Operation | Result |
|---|---|---|
| GitHub | Anonymous HTTPS navigation to a completed titled document | Passed |
| Wikipedia | Anonymous HTTPS navigation to a completed titled document | Passed |
| Figma | Anonymous landing page | Passed. Editor and collaboration pending |
| Microsoft 365 | Follow redirect to a titled Microsoft landing page | Passed. Account and document editing pending |
| YouTube | Wait up to 20 seconds for a titled document with loading complete | Inconclusive at the deadline. Playback remains untested |
| First-party test account | Server issues unique expiring HttpOnly cookie. Destroy view and re-request account | Passed in original profile. Other profile returned guest |
| Relaunch | Normal AppKit termination after ten-second settling interval, then launch a new process | Two successful runs with retained profile stores. An earlier settled run without retained stores failed |
| Immediate graceful quit | Terminate without the settling interval after creating the new session | Failed in captured run; second process received guest |
| OAuth code + PKCE | Two local origins, redirect, verified state, single-use authorization code and server-side token exchange | Passed. Google, Microsoft and embedded popup policies pending |
| WebRTC | Two local peer connections, host candidates, wait for the first echoed data-channel message | Both peers gathered two candidates. No echo within deadline. Camera, microphone, TURN and external calls pending |
| Passkeys | Secure-context interface observation | PublicKeyCredential exposed. Registration, user presence and assertion pending |
| Protected media | Secure-context interface observation | EME interface exposed. FairPlay license and protected playback pending |
| Local MV3 password-filler fixture | In the fis shell: content script button, message to service worker, storage read, toolbar popup shown | Passed by driving the running app on macOS 26.4. Typing into the popup was not exercised |
| 1Password 8.12.46.29, Firefox MV2 build | Load in the fis shell, start the background page, press the toolbar button | Background reports finished initializing; desktop-app ports refused and handled; onboarding page opens and renders. Needs the API shim. Sign-in and autofill not attempted |
| Script popup on the shell fixture | `window.open` from a page, then read `window.opener` in the new tab | Opens as a tab with the opener present. Provider sign-in popups not tried |
| Popup-less MV2 control (`experiments/extension/clicker`) | Toolbar press reaches the background page, which opens a tab | Passed. Fails if the `browser` global is wrapped |
| Bitwarden 2026.11.0, Firefox MV2 build | Load in the fis shell, run the background page, open the toolbar popup | Popup renders its sign-in carousel; background idle near 1% CPU with the companion heartbeat answered. Sign-in, save and autofill not attempted |
| Local MV3 extension | Load an original manifest and execute a host-granted loopback content script | Passed in standalone native WebKit harness. Library and controller explicitly use the same data store |
| Bitwarden, 1Password | Install, unlock, autofill and verify host grant/revocation | Untested |
| uBlock Origin, Dark Reader, Stylus | Validate filtering, rule updates, cosmetic overrides and disabling | Untested |
| SponsorBlock, Vimium, React Developer Tools | Confirm timeline skip, keyboard dispatch and inspector integration respectively | Untested |

**Manual release gates.** Sign into dedicated accounts for Google, GitHub, Slack, Discord and Microsoft 365. Test refresh and logout isolation in two profiles. On a test relying party, register a passkey and complete a second assertion after relaunch. Make a two-party call, share a screen and interrupt the network. Play licensed video with an entitled test account. Validate banking redirects, streamed downloads, WebAssembly apps, and retain form text during background pressure. Record the app build, OS build, site/extension version, steps and observed outcome. Use the same operations in Safari for control failures.

For accessibility, navigate from address field to web content and back with the keyboard, inspect meaningful roles and names in Accessibility Inspector, then repeat with VoiceOver. Verify a native overlay receives clicks above a live page, respects Escape, restores focus and remains usable at larger text sizes. The programmatic focus and hit-test experiment covers only part of that sequence.

Raw observations are in results/sites.tsv, results/oauth.txt, results/capabilities.txt, results/extension.txt, results/cookie-run-1.txt, results/cookie-run-2.txt and results/quick-quit.txt.

A separate endurance test issued one persistent HttpOnly cookie, allowed the writing process to settle, then launched 100 independent reader processes. All 100 read back the signed-in account in the original profile and guest in the second profile. The server recorded 203 control requests and zero blocked fixture requests. This exercises an established login. The rapid-quit failure for a newly issued cookie remains open. See results/100-relaunches.txt.
