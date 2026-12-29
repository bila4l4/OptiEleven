# The website of 3.0

It waits here until 3.0 is released. `docs/`, `run.ps1` and `tools/site-template.html` are the ones of today and must stay as they are until then: installed copies of 2.9 and its tests read them.

See it: `tools\build-site.ps1 -Preview <a folder that does not exist>` and open that folder with a local server.

| Here | On the day of the release |
|---|---|
| `run.ps1` | `run.ps1` |
| `site-template.html` | `tools/site-template.html` |
| `assets/*` | `docs/assets/` |
| `screenshots/*` | `docs/screenshots/`, in place of the pictures of 2.9 that the README no longer uses |

Then run `tools\build-site.ps1`, delete this folder and the `-Preview` part of the script, and move what `tests/Site3.Tests.ps1` checks to the new paths.

Before that, check that what the page says is true:

- "A free AI", 2 reports and 10 questions a week: the server (`server/`) has to be running.
- VirusTotal without a key of your own: it needs the permission of VirusTotal. Until then the page has to say that you add your own free key.
- 29 MB, 0.2 seconds and 45 MB of memory: measure the package of the release again (`rs/measure.ps1`).
- The blue window of Windows: take that part out if the release is signed.
- The README has a Privacy part for 3.0, because the page links to it.
- The pictures of Measure FPS and of the games show the names of two real games (Cyberpunk 2077 and Fortnite) with made-up numbers and a drawn cover. The page says so. Take them again with invented names if that is not enough.
