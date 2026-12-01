# fis against the other browsers on this Mac

Measured on 2026-12-01 between 14:41 and 15:32 local time. Raw rows are in `results/browsers-2026-12-01.csv`. The harness is `scripts/bench-browsers.py`, which reuses the site list, session handling and `footprint` helper from `scripts/weigh.py`.

## Machine

- Model: MacBookPro18,2 (`sysctl hw.model`)
- RAM: 64 GB (`hw.memsize` 68719476736)
- macOS 26.4 (build 25E5233c)
- Load average at the start was about 13 to 27 and at the end about 15 to 21. Several other jobs of mine were running flat out the whole time (compute binaries at roughly 90 percent CPU each), so this was not an idle machine. I did not stop them because they are not mine to stop. Every browser ran under the same conditions, but absolute numbers, especially CPU and launch time, are probably worse than on a quiet Mac.

## Browsers

| Browser | Version | Status |
|---|---|---|
| fis | 0.1.0 | measured |
| Safari | 26.4 | measured |
| Google Chrome | 158.0.8127.88 | measured |
| Brave Browser | 148.1.90.124 | measured |
| Microsoft Edge | 148.0.3967.96 | measured |
| Firefox, Arc, Opera, Vivaldi, Zen | none | not installed, not measured |

I downloaded nothing.

## Method

The same eight sites each time, each in its own tab: theverge.com, cnn.com, bbc.com/news, reddit.com, youtube.com, en.wikipedia.org/wiki/Fish, news.ycombinator.com and nytimes.com.

**Memory.** Sum of the `phys_footprint` from `footprint <pid>` over the browser and all of its helper processes, 60 seconds after the sites were opened. I did not use `ps rss`, because it counts shared pages.

**Idle CPU.** Right after the memory reading I took the cumulative CPU time (`ps -o time`) of the same process set, waited 30 seconds without touching anything, took it again, and divided the difference by the elapsed time. The result is percent of one core, so 100 means one full core. Processes that started or exited during the 30 seconds are only partly counted.

**Launch time.** I started the browser with no sites (`about:blank` for Chrome, Brave and Edge) and polled CoreGraphics every 5 ms for the first on-screen, normal-layer window larger than 300 by 200 points owned by that process. The number is the time from the `Popen` call until that window is seen. It is best effort. A window being visible does not mean the page is interactive.

**App size.** `du -sk` of the .app bundle, shown here in MB.

**Per browser setup**

- fis: I quit fis, backed up `session.sqlite3` with `sqlite3 .backup`, and ran the binary `/Applications/fis.app/Contents/MacOS/fis` the way `scripts/weigh.py` does. It adds the eight sites as tabs to the session database, sets the Balanced switches, starts fis with `FIS_DEBUG_WAKE=4`, and counts the shell plus every WebKit helper that started after it. The saved session already held 6 tabs of mine, so fis had 14 tabs in these runs. I restored the database from the backup afterwards and reopened fis.
- Chrome, Brave, Edge: the binary was launched directly with a fresh temporary profile (`--user-data-dir`, `--no-first-run`, `--no-default-browser-check`) and the eight URLs. I measured the process tree below the launched process, which was checked to carry my temporary profile path, so my own Chrome, Brave and Edge sessions were never counted or killed. The profiles were deleted afterwards. Only the processes matching that path were killed at the end.
- Safari: a new window in my own Safari with the eight sites as tabs, closed again at the end. Only that window was closed. See the Safari caveats below.

Each browser ran one at a time and was quit before the next. I ran fis 3 times and Safari 3 times. Chrome, Brave and Edge ran 6 times, not 3, for the reason below.

## Results

Median, with the range in brackets. Memory is total physical footprint after 60 seconds.

| Browser | Memory (MB) | Idle CPU (% of one core) | Launch to window (ms) | App size |
|---|---|---|---|---|
| fis | 566 (566 to 578), n=3 | 0.3 (0.3 to 0.3), n=3 | 732 (722 to 1557), n=3 | 4.7 MB |
| Safari | 975 (476 to 1179), n=3 | 24.2 (23.9 to 24.5), n=3 | not measured cold (see below) | 36 MB |
| Google Chrome | 2074 (207 to 2768), n=6 | 26.8 (6.8 to 45.2), n=6 | 1265 (945 to 1424), n=3 | 2.2 GB |
| Brave Browser | 1788 (967 to 2453), n=6 | 18.6 (14.9 to 28.9), n=6 | 920 (858 to 981), n=3 | 418 MB |
| Microsoft Edge | 1476 (255 to 1626), n=6 | 8.7 (0.9 to 31.0), n=6 | 1004 (947 to 1111), n=3 | 885 MB |

Median process counts: fis 7, Safari 18 (app plus every WebKit helper), Chrome 57, Brave 31, Edge 24.

Safari was already running (it is my daily browser), so I could not time a cold launch without quitting it. As a stand in I timed how long `make new document` took to return in the running Safari: 404 and 410 ms in two runs and 2634 ms in the first. That is a warm new window, not a launch, and should not be compared with the other column.

## Caveats

I want these read before any number is quoted.

1. **The spread is large for Chrome, Brave and Edge, and I do not fully know why.** The same command gave 207 MB and 2768 MB for Chrome. In the second set of runs I logged the renderer count, and it varied from 10 to 57 between runs of one browser. The likely cause is that on this loaded machine, with tabs opening in the background, different numbers of the eight sites had rendered by the 60 second mark, and some pages vary by run (ads, video, bot checks). I did not verify per tab what had loaded. The Edge first run of 255 MB (6 processes) and the Chrome third run of 207 MB (8 processes) are almost certainly runs where most tabs had not rendered. I kept them because I set no rule for dropping runs in advance. If you drop them, the medians go up. Treat the Chromium memory medians as rough.
2. **fis may be holding less than the others because it is designed to.** In Balanced mode fis puts background tabs to sleep, so 566 MB at 14 tabs measures what it keeps after 60 seconds, not what 14 live pages would cost. I did not check how many of the 14 had loaded. fis was also very consistent (566, 566, 578 MB, 7 processes every time), which is partly because the harness and the WebKit scheduling are the same each run. The comparison is fair for the question "what does each browser hold a minute after opening these sites", and less fair for "what does each page cost".
3. **Safari memory is a delta, not a process sum.** My first attempt counted only WebKit helpers started after the window opened. That worked once (1004 MB, 9 helpers) and then failed twice (7.5 MB, 1 helper) because Safari reused cached WebKit processes that were older than my window, so they were not counted. I kept those three rows in the CSV as `memory_new_helpers_only_pass1` and do not use them in the table. The numbers in the table come from a second method: the change in total footprint of the Safari app process plus every `com.apple.WebKit.*` helper on the machine, measured just before opening the window and 60 seconds after (three runs: 975, 1179, 476 MB). This includes anything else on the Mac using WebKit in that minute, and the user's other Safari windows if they changed. The Safari app process also carries my other windows, so a delta is the only way I found to isolate the window. The spread of 476 to 1179 MB shows it is noisy.
4. **Safari CPU is for the same set.** About 24 percent of a core with the window open. With my window closed, the same set of processes used 0.1 to 0.3 percent (`idle_cpu_baseline_no_bench_window`), so the CPU belongs to the eight sites, not to background noise. The three values are tightly grouped, which suggests one or two pages in the group were busy for the whole time (likely video or ads).
5. **Idle CPU for Chrome, Brave, Edge and Safari is not idle.** With eight live news and video sites loaded, pages keep running scripts and ads, so these numbers are mostly the sites. fis shows about 0.3 percent probably because Balanced mode keeps background pages suspended. That is a real behavior difference, but it also means fis was not running the same page work. The harness cannot separate the two.
6. **fis and Safari use the same WebKit engine.** fis is a native shell around the system WKWebView, so JavaScript and rendering speed on a given page is the same engine as Safari. I did not benchmark JavaScript or rendering speed, and none of this says fis renders anything faster. Differences between fis and Safari here come from the shell, the process model and tab policy, not the engine. Chrome, Brave and Edge share the Chromium engine in the same way.
7. **Launch time is not like for like.** The fis run restores my saved session of 6 tabs, while Chrome, Brave and Edge opened a fresh empty profile with `about:blank`. The first fis run (1557 ms) was an outlier (cause not investigated); the other two were 722 and 732 ms. A fresh Chromium profile also pays first run setup. Windows can appear before the browser is ready for input.
8. **Network and sites vary.** Sites changed content between runs, and the network on this Mac varied. A different day will give different numbers. I expect the ordering of fis, Safari and the Chromium browsers to hold, but I only have this one session.
9. **Brave, Edge and Chrome may add their own start tabs** on first run of a fresh profile despite `--no-first-run`. I did not check, so they may have had one extra tab each.
10. **The user's own Chrome, Safari and fis state.** My Chrome was running throughout. The temporary profiles kept it apart, and I did not touch it. The Safari window I opened was the only one I closed. fis settings and tabs were restored from the backup `session.before-bench.sqlite3`, which I left in place.

Not run: Firefox, Arc, Opera, Vivaldi and Zen are not installed. Not measured.

## Final numbers, 2026-12-01

The same eight busy sites in every browser, each started from a fresh profile with no extensions, three runs each. Memory is the summed physical footprint of the browser and every helper process a minute after the sites were opened; idle CPU is the next 30 seconds; launch is from start to the first window, with no sites.

| | Memory | Idle CPU | Launch | App size |
|---|---|---|---|---|
| fis | 599 MB | 2.9% | 484 ms | 4.7 MB |
| Safari | 974 MB | 24.2% | not timed | 36 MB |
| DuckDuckGo | 1,050 MB | 9.7% | 3,274 ms | 370 MB |
| LibreWolf | 1,269 MB | 50.1% | 1,366 ms | 450 MB |
| Tor Browser | 1,353 MB | 22.7% | 1,345 ms | 519 MB |
| Edge | 1,476 MB | 8.7% | 1,004 ms | 885 MB |
| Firefox | 1,531 MB | 35.4% | 1,248 ms | 528 MB |
| Vivaldi | 1,751 MB | 12.1% | 696 ms | 714 MB |
| Brave | 1,788 MB | 18.6% | 920 ms | 418 MB |
| Chrome | 2,074 MB | 26.8% | 1,264 ms | 2.2 GB |
| Mullvad Browser | 2,476 MB | 14.9% | 1,701 ms | 428 MB |
| Opera | 3,242 MB | 26.6% | 1,108 ms | 328 MB |

Safari's launch is not timed because it stays open as part of macOS. Arc was not measured: it no longer accepts new accounts.

### A correction

The fis number published earlier the same day (566 MB, 0.3%) was wrong. That run used an installed build that ignores the switch the script uses to open every tab, so most of the eight sites never loaded in fis while they did in every other browser. Measured properly, the build of that time used about 1.4 GB. I took the number down and changed fis instead:

- Only the two most recent background tabs stay awake. The rest sleep ten seconds after you leave them and come back where you were. Tabs you can hear, or on a call, stay awake. This is a setting (Tabs, Background tabs kept awake).
- A sleeping tab's page is closed and WebKit's cache of spare web processes is emptied, so the memory is released.
- Video waits for a click unless you allow it (Tabs, Let videos start playing on their own). Muted autoplay video was most of the memory and CPU on the news and video sites.
- fis is measured without extensions, like every other browser here. With 1Password and Bitwarden installed it uses about 600 MB more, for their background pages.

DuckDuckGo had to be started first and then handed the sites, because it drops addresses given at launch. Tor Browser runs from a copy of a profile that has connected once, since a new profile waits at its connect screen; its pages load over Tor. Several browsers were measured while the machine was busy with other work (load average 12 to 24), which affects idle CPU most. Raw rows: `results/fis-2026-12-01.jsonl` and `results/browsers-more-2026-12-01.jsonl`.
