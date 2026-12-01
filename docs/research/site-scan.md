# Does fingerprint masking break sites?

Run on 1 December 2026 with `fis --scan experiments/sites.txt <mode>` (lab builds only). Each site loads in a fresh private page in a visible 1200 by 800 window, waits until loading stops or 30 seconds pass, then waits 4 more seconds and records the page's text length, element count, loaded images and script errors. Raw rows are in `results/scan-masked.tsv` (all 50 sites, Private mode, masking on) and `results/scan-plain.tsv` (the suspicious ones again, masking off).

## Result

I could not tie any breakage to the mask.

Thirteen of fifty sites looked wrong in the first masked pass. Eight of them looked the same with masking off, so the mask is not the cause:

| Site | What happened | Likely cause |
|---|---|---|
| YouTube | Page shell, almost no text | Same with masking off. Possibly the blocklists or the test window |
| Reddit, eBay (error page), Booking, ESPN | Near-empty page | Same with masking off. Bot checks on a fresh, cookieless visitor |
| Stack Overflow | "Just a moment..." | Cloudflare's bot check, with and without masking |
| WebGL Aquarium | Little text | It is a canvas demo, so little text is expected |
| time.is | Never stopped loading | Same with masking off |

The other five (PayPal, IMDb, Slack, Zoom, Dropbox) were blank with masking on and fine with it off, in that first pass. Rerun on their own:

| Run | PayPal | IMDb | Slack | Zoom | Dropbox |
|---|---|---|---|---|---|
| Private, masking on, first pass | blank | blank | blank | blank | blank |
| Private, masking off | fine | fine | fine | fine | fine |
| Balanced, masking on | fine | blank | fine | fine | fine |
| Private, masking on, rerun 1 | fine | fine | blank | fine | fine |
| Private, masking on, rerun 2 | fine | blank | fine | fine | fine |

The failures move around between runs, and leaving out any one group of the Private-mode changes (date object, Intl, screen and media queries, time zone text) made Slack and Zoom load every time, which is what you would also see if they were just intermittent. My reading: these sites sometimes serve an empty page to a visitor that has made fifty fast cookieless requests from one address, whatever the browser does. IMDb is the one to watch, since it failed in three of five masked runs and passed the one unmasked run. Five runs is too few to say more.

## Not covered

- Signed-in use. Every visit was a fresh private page with no cookies.
- Interaction: typing, playing video, paying, uploading.
- Sites that check the time zone against the IP address. A VPN in another country already makes them disagree.
- The YouTube result needs a look in a normal tab.

`FIS_MASK_SKIP=<parts>` in a lab build leaves mask parts out, for repeating this. The parts are tostring, canvas, webgl, audio, cores, plugins, screen, media, zone, datetext, locale, intl and dateproxy.
