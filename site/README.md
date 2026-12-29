# The website of 3.0

It waits here until 3.0 is released. `docs/`, `run.ps1` and `tools/site-template.html` are the ones of today and must stay as they are until then: installed copies of 2.9 and its tests read them.

See it: `tools\build-site.ps1 -Preview <a folder that does not exist>` and open that folder with a local server.

| Here | On the day of the release |
|---|---|
| `run.ps1` | `run.ps1` |
| `repo/README.md`, `repo/README.es.md` | `README.md`, `README.es.md` |
| `site-template.html` | `tools/site-template.html` |
| `assets/*` | `docs/assets/` |
| `screenshots/*` | `docs/screenshots/`, in place of the pictures of 2.9 that the README no longer uses |

Then run `tools\build-site.ps1`, delete this folder and the `-Preview` part of the script, and move what `tests/Site3.Tests.ps1` checks to the new paths.

Before that, check that what the page says is true:

- "A free AI", 2 reports and 10 questions a week: the server (`server/`) has to be running, with the key of Groq for the AI in reserve (without it, take Groq out of the README and of the text before sending).
- VirusTotal without a key of your own: it needs the permission of VirusTotal. Until it comes, the page and the README say that you add your own free key.
- 29 MB, 0.2 seconds and 49 MB of memory: measure the package of the release again (`rs/measure.ps1`).
- The blue window of Windows: take that part out if the release is signed.
- The README says the same about the free AI, the seconds and the memory, and that releases are not signed: change it in both languages if it is not so.
- Take out of the README what is only of a change of version ("Coming from 2.9") some releases later.
- The pictures of Measure FPS and of the games show the names of two real games (Cyberpunk 2077 and Counter-Strike 2) with made-up numbers and a drawn cover. The page says so. Take them again with invented names if that is not enough.
