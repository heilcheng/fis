# Mac browser interface design comparison

I compared the interface design of nine Mac browsers against fis, using official docs, release notes and press coverage from late 2025 to 1 December 2026. Where I could not reach a source that states a fact, I wrote "unconfirmed" instead of filling it from memory, so many cells are unconfirmed on purpose. fis's own row was supplied by the project and was not researched.

## Arc status

Arc's development was halted in May 2025 as The Browser Company moved to Dia, and Atlassian agreed to buy the company in September 2025. A report dated 23 October 2026 says Arc is being discontinued: new accounts are disabled, Arc Search loses sign-in and AI on 23 November, and the desktop apps stop working on 22 December 2026. This rests on a single secondary outlet, and I did not retrieve the company's own announcement.

## Table

| Browser | Engine | Vertical tabs in a sidebar | Built-in split view | Profiles or spaces (separate cookies) | Reader mode with highlights and notes | PDF annotation saved into file | Native macOS UI | No account needed for core features | Content blocker on by default | App size on disk |
|---|---|---|---|---|---|---|---|---|---|---|
| fis | WebKit (system) | yes | yes | yes | yes | yes | yes | yes | yes | yes |
| Safari 26 | WebKit | partial | unconfirmed | yes | partial | unconfirmed | yes | unconfirmed | unconfirmed | unconfirmed |
| Chrome | Blink | yes | yes | unconfirmed | partial | partial | unconfirmed | unconfirmed | unconfirmed | unconfirmed |
| Arc | Blink | unconfirmed | yes | yes | unconfirmed | unconfirmed | unconfirmed | no | unconfirmed | unconfirmed |
| Zen | Gecko (Firefox based) | yes | yes | yes | unconfirmed | unconfirmed | no | unconfirmed | unconfirmed | unconfirmed |
| Brave | Blink | yes | yes | unconfirmed | unconfirmed | unconfirmed | unconfirmed | unconfirmed | unconfirmed | unconfirmed |
| Firefox | Gecko | yes | yes | unconfirmed | unconfirmed | unconfirmed | no | unconfirmed | unconfirmed | unconfirmed |
| Edge | Blink | yes | yes | unconfirmed | partial | partial | unconfirmed | unconfirmed | unconfirmed | unconfirmed |
| Vivaldi | Blink | yes | yes | unconfirmed | partial | unconfirmed | unconfirmed | unconfirmed | unconfirmed | unconfirmed |
| Orion | WebKit | yes | unconfirmed | partial | partial | unconfirmed | yes | yes | yes | unconfirmed |

## Notes per browser

- Safari 26: Not in Safari 26. Vertical tabs arrive in Safari 27.3 (developer beta from 3 Nov 2026).; Apple guide lists Create profiles.; No split view topic in Apple's Safari guide; not confirmed either way.; A third-party vendor says Reader has no highlighting; no Apple source.; First-party Apple app; no toolkit document fetched.
- Chrome: Optional, via right-click; rolled out April 2026.; Added February 2026.; Reading mode exists; sources do not mention highlights.; Highlight, signature and notes added Feb 2026; whether saved into the file is not stated.
- Arc: Up to four tabs per window.; Spaces can carry separate profiles.; Sources agree an account was needed; they disagree on how strictly. Official help page not retrieved.; Development halted May 2025; wind-down announced 23 Oct 2026, desktop apps stop 22 Dec 2026.
- Zen: Reviewers say each space keeps its own cookies and session; official docs page not retrieved.; Neowin lists 73.6 to 89 MB downloads but not the platform; treated as unconfirmed.
- Brave: Optional, disabled by default (1.52).; Right-click a tab, New split view; a Nov 2026 report says the option is missing when vertical tabs are on.; Only Leo AI over PDFs found, no annotation.
- Firefox: Optional, since Firefox 136.; Stable from Firefox 149 (24 March 2026).
- Edge: Immersive Reader declutters and adjusts text; highlights not stated.; Microsoft says highlight and markup tools exist; saving into file not stated; Mac availability not stated.
- Vivaldi: Per Fast Company (older article), tabs can sit in a sidebar.; Tab tiling, per Vivaldi help.; Reader View exists; notes are a separate feature, not tied to the reader.
- Orion: Named windows sync; profiles not described.; One-click reader; highlights not mentioned.; Kagi says iCloud sync needs no external logins.; Not mentioned in Kagi docs.

Safari note: the Safari 26 column reflects Safari 26. Vertical tabs are only in the Safari 27.3 developer beta.

## Sources

- Arc: https://alternativeto.net/news/2026/10/the-browser-company-confirms-arc-browser-sunset-directs-users-to-ai-powered-successor-dia/
- Arc: https://www.theregister.com/2025/09/04/atlassian_browser_company/
- Arc: https://techcrunch.com/2023/10/27/startup-browser-maker-arc-now-lets-you-share-spaces-folders-and-split-views-with-non-arc-users/
- Safari 26: https://sixcolors.com/post/2026/11/safari-update-brings-vertical-tabs-adaptive-dark-mode-ai-integration/
- Safari 26: https://support.apple.com/guide/safari/welcome/mac
- Safari 26: https://web-highlights.com/tutorials/browser/safari/reader-mode
- Chrome: https://www.macrumors.com/2026/02/19/chrome-split-view-pdf-annotations/
- Chrome: https://blog.google/products-and-platforms/products/chrome/new-chrome-productivity-features/
- Firefox: https://www.mozilla.org/firefox/136.0/releasenotes
- Firefox: https://blog.mozilla.org/firefox/split-view/
- Zen: https://www.omgubuntu.co.uk/2025/08/zen-browser-is-what-mozilla-firefox-should-be
- Zen: https://www.neowin.net/software/zen-browser-1193b/
- Brave: https://brave.com/blog/vertical-tabs/
- Brave: https://piunikaweb.com/2026/11/10/brave-browser-introduces-more-convenient-way-to-open-split-view/
- Edge: https://www.microsoft.com/edge/features/vertical-tabs
- Edge: https://www.microsoft.com/edge/business/productivity
- Vivaldi: https://help.vivaldi.com/desktop/tabs/tab-tiling/
- Vivaldi: https://www.fastcompany.com/90684502/best-productivity-browser-vivaldi-chrome
- Orion: https://help.kagi.com/orion/faq/faq.html
- Orion: https://blog.kagi.com/orion-features
