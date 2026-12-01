# How Cover Your Tracks judges a fingerprint, and what fis does about it

Written 1 December 2026 from the test's source code (github.com/EFForg/cover-your-tracks, last commit 27 October 2026) and from runs in fis.

## How the verdict is chosen

The page collects a set of values, sends them to EFF, and gets back how many browsers in the last 45 days had the same set. The line under "Protecting you from fingerprinting?" is then picked in `static/fetch_whorls.js`:

| Condition | Verdict |
|---|---|
| At least 4 of 5 values differ between two domains | randomized fingerprint |
| Nobody else has the same set | unique fingerprint |
| 2 to 10 others | not protected |
| 11 to 50 others | partial protection |
| More than 50 others | non-unique fingerprint |

The five values are the canvas hash, the WebGL hash, the audio value, the plugin list and the processor count. The test first measures them on a second domain (`fetch_first_party_isolated_whorls.js`), carries them to the results page, and compares. Each value is also measured twice on each page. A value that changes between those two readings is recorded as the word "randomized" on both domains, so it compares as equal and does not count. To count, a value has to hold still on one site and differ on another.

## What this means for a small browser

"Non-unique" needs more than 50 other visitors with the same set of values. Tor Browser and Mullvad Browser get there by making every copy report the same things and by having many users. A browser with few users cannot reach it by any setting, and Safari itself usually does not either, because screen size, time zone, language and fonts already separate people.

"Randomized" is the result Brave gets, and it is reachable: change the values per site so that two sites cannot compare notes.

## What fis does

In Balanced and Private, `src/mask.js` runs in every frame before the page's scripts. It keys its changes to the site (last two labels of the host name) and to a random value made at launch.

| Value | Change |
|---|---|
| Canvas, WebGL image | lowest bit flipped in a few pixels of what is read back |
| Audio | a few samples nudged by about one part in a hundred million |
| Plugins | the file name is a per-site token |
| Processor count | 8 everywhere, the most common value |
| Graphics card name | "Apple GPU" everywhere |
| Time zone (Private) | UTC |
| Screen (Private) | 1440 by 900, or 1920 by 1080 when the window is larger |

## Runs

| Build | Mode | Verdict |
|---|---|---|
| Before masking | Private, Lockdown Mode in every tab | unique fingerprint |
| Canvas, WebGL and audio masking | Private, Lockdown Mode in every tab | unique fingerprint |
| All of the above | Private, Lockdown Mode in private tabs only | randomized fingerprint |

The second run failed because Lockdown Mode removes WebGL and Web Audio. A missing value is the same on both domains, so only canvas, plugins and processor count could differ, and three is not enough. That is why Private no longer turns Lockdown Mode on in every tab. Lockdown Mode is still a switch in Settings, and it is still worth having against attacks on the browser itself. It is not a fingerprinting defence: few people use it, and a page can tell.

## What the result does not mean

- The verdict says two sites cannot match their fingerprints of you by these five values. It does not say you are anonymous.
- Your IP address is outside all of this. That is the VPN's job.
- Fonts, language and CSS media queries are unchanged. A tracker can still use them, together with the IP address, to make a good guess.
- A script can detect that functions were replaced, for example by measuring inside a worker, which the mask does not reach. Detecting the mask does not recover the real values, but it marks the browser as one that masks.
- The processor count has three possible values, so two sites get the same one a third of the time. The test still passes when the other four differ.
- Signing in to a site identifies you to that site whatever the fingerprint says.

## AmIUnique, 1 December 2026

AmIUnique still says "unique", and it will for any browser that adds noise: it compares the exact canvas, WebGL and plugin readings against its whole dataset, so a reading that changes per site never matches anyone (0.00%). Plain Safari is also reported unique. What it cannot show is whether two sites can link a visit, which is what the EFF test measures.

I ran it in fis in Private mode with no stored cookies, changed what stood out for the wrong reason, and ran it again:

| Value | Before | After |
|---|---|---|
| User agent | Safari 26.0 on macOS 26.4, 0.03% | follows the system, Safari 26.4 (0.05%, a new version) |
| Accept-Language | en-GB, 2.17% | en-US, 21.96% |
| navigator.language | en-GB, 3.07% | en-US, 13.78% |
| Processor count | a per-site 4, 6, 8, then 10: 1.51% | 8, 25.16% |
| Media devices | 1 audioinput, 1.74% | one microphone and one camera before permission, 17.17% |

The processor count no longer varies, so the EFF test now counts four changing values (canvas, WebGL, audio and the plugin file name) and still reports a randomized fingerprint. The plugin file name stays a per-site token for that reason. Language only changes in Private mode and only after fis is started in it.
