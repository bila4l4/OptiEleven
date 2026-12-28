# Step 5 of OptiEleven 3.0: Check a file, with the server

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a page where the person drops a file and gets a number from 0 to 100, one of four words and one sentence that says why, inside our window.

**Architecture:** `core::files` has the rules (no Windows, no network) and the reading of a file (fingerprint, signature, origin, Defender). `app::files` is the state of the page and its thread. `server/` is a Cloudflare Worker that asks VirusTotal with our key. The app has no address of the server yet, so it uses the key of each person.

**Tech Stack:** Rust 2024, `windows` 0.101 (BCrypt, WinTrust, DPAPI, WinHTTP), WinUI through `rs/reactor`; the server is plain JavaScript with no packages, tested with `node --test`.

**Spec:** `design/2026-12-28-optieleven-3.md`, "Check a file" and "Server".

## Global constraints

- Only the SHA-256 of the file leaves the PC, never the file or its name, and only after the person agrees.
- The app never deletes, moves, opens or quarantines the file. Defender runs with `-DisableRemediation`.
- The key of VirusTotal is kept with DPAPI for that account, and is never written in a log, an error or the history. No key of ours is in the repository or in the program.
- The network goes only to `www.virustotal.com` (and to our server when there is one), over HTTPS.
- Any detection by Defender, or by 5 or more engines, is Dangerous, whatever the rest says.
- A file that VirusTotal does not know, or that could not be asked, never gets more than Probably safe.
- Texts are in Spanish in the code, and in `en`, `fr` and `ar`. Little text. VirusTotal is named as the source, without its logo.
- On the owner's PC only the demo window runs. The dangerous test file (EICAR) is put together in memory and only on GitHub.

## Review focus

- A file that is being written, locked, deleted while it is read, of 0 bytes, or of many GB: it answers or says why, and the window never waits.
- Another file is dropped while the first is being checked: the old answers do not show up on the new one.
- A file that Defender blocks when it is opened (Windows error 225) is a threat, not "it could not be read".
- Another antivirus is installed, so Defender is passive: the page says so and goes on without it.
- A wrong key, the limit of a minute and the limit of a day are three different messages.

## The number

The first line that fits decides. "Clean" for VirusTotal means that 40 or more engines gave an answer and none flags it. A *program* is a file that Windows runs (`exe scr com pif bat cmd ps1 vbs js jse wsf hta msi msix appx lnk jar reg cpl dll sys`), or anything whose content starts as a program. A *package* is `zip rar 7z iso img cab docm xlsm pptm`.

| When | Points |
|---|---|
| Defender finds a threat | 2 |
| 5 or more engines flag it | 20 minus one for every 4 engines, at least 1 |
| It hides what it is: `invoice.pdf.exe`, a program with the name of a photo, a hidden character that turns the name around, many spaces before the ending | 10 |
| The signature was withdrawn or is not trusted by Windows on purpose | 15 |
| The signature does not match the file: it was changed after signing | 30 |
| 3 or 4 engines | 41 |
| 1 or 2 engines, without a valid signature | 50 |
| 1 or 2 engines, with a valid signature | 62 |
| Clean, seen for less than 7 days | 74 |
| Clean, with a valid signature | 97 |
| Clean, not a program | 94 |
| Clean, a program without a signature | 87 |
| Not known, or not asked, with a valid signature | 74 |
| Not known, or not asked: a program without a signature | 45 |
| Not known, or not asked: a package that came from the Internet | 55 |
| Not known, or not asked: the rest | 70 |

Without Defender and without VirusTotal, the last four lose 15. Words: Safe from 85, Probably safe from 60, Suspicious from 25, Dangerous below.

---

### Task 1: the rules

**Files:** create `rs/core/src/files/{mod,answer,name,links,defender,virustotal}.rs`, `rs/core/tests/files.rs`.

**Produces:**
- `answer(facts: &Facts) -> Answer { points: u8, word: Word, why: Why }`; `Facts { kind: Kind, trick: Option<Trick>, from_internet: bool, signature: Signature, defender: Defender, engines: Engines }`
- `Kind { Program, Package, Other }`, `kind(name, head: &[u8]) -> Kind`, `trick(name, head) -> Option<Trick { Double, Content, Turned, Spaces }>`
- `Signature { Valid(String), None, Changed, Withdrawn, Unknown }`
- `Defender { Clean, Threat(Option<String>), Off, Failed }`, `defender::read(code, output) -> Defender`
- `Engines { Known(Known { flagged, asked, first_seen: Option<u64> }), Unknown, NotAsked(NoAnswer) }`, `virustotal::read(json) -> Option<Known>`, `virustotal::is_key(text) -> bool`, `file_url(sha)`, `page_url(sha)`, `search_url(text) -> Result<String, &'static str>`

- [ ] Tests: one for each line of the table and each limit of a word; Defender as the tests of 2.9 have it; names with two endings that are honest (`setup.v1.2.exe`, `archive.tar.gz`); links as in 2.9 (`#` is cut, spaces are refused, 2048 at most); the numbers of VirusTotal without a field, with 0 engines, and with text that is not JSON
- [ ] See them fail, write it, see them pass, commit

### Task 2: reading the file

**Files:** create `rs/core/src/files/read.rs`; test `rs/core/tests/files_read.rs`.

**Produces:** `fingerprint(path, stop: &dyn Fn() -> bool) -> Result<Seen { sha256, size, head }, ReadError>` with `ReadError { Missing, Busy, Denied, Folder, Virus, Stopped, Other }`; `signature(path) -> Signature`; `origin(path) -> Option<Origin { zone: u8, host: Option<String> }>`; `scan(path, stop) -> Defender`.

- [ ] Tests on this PC, which only read: the SHA-256 of an empty file and of `abc`; a file bigger than one block; a folder; one that is not there; one opened by another without sharing; stopping; `kernel32.dll` and `notepad.exe` are signed by Microsoft (one inside, one in a catalogue); a copy with one byte changed is `Changed`; the mark of a download with and without its host; a clean file with Defender
- [ ] On GitHub only: the EICAR text, put together from pieces, is a threat
- [ ] Withdrawn certificates are looked up only in what Windows already has, so that there is no other connection
- [ ] See them fail, write it, see them pass, commit

### Task 3: VirusTotal from the app

**Files:** modify `rs/app/src/net.rs`; create `rs/app/src/key.rs`; tests `rs/app/tests/{net,key}.rs`.

**Produces:** `net::ask(url, most, headers: &[(&str, &str)]) -> Result<Vec<u8>, NetError>` with `NetError::Refused` for 401 and 403 and `NetError::Spent` for the limit of a day; `key::{save, load, forget}(folder)`.

- [ ] Tests: only the allowed hosts; the key comes back the same, the file on disk does not contain it, a damaged file is no key; a real question with a made-up key is `Refused` (ignored here, run on GitHub)
- [ ] See them fail, write it, see them pass, commit

### Task 4: the state and its thread

**Files:** create `rs/app/src/{files,guard}.rs`; modify `state.rs`, `worker.rs`; tests `rs/app/tests/{files,guard}.rs`.

**Produces:** `FileMessage`, `FileOrder`, `Files` with `checked() -> Option<&Checked>`, `needs_key()`, `problem()`; `Guard` with what Windows does given from outside, like `Shelf`. `Settings.virustotal: Option<bool>`.

- [ ] Tests: the parts come in any order and the answer waits for all; a new file drops the answers of the old one; each problem has its text; without a key the answer is given with the rest and the page offers to add it; a key that is refused is said and asked again; the key never shows up in what `Debug` prints
- [ ] See them fail, write it, see them pass, commit

### Task 5: the page

**Files:** create `rs/app/src/view/files.rs`, `rs/app/src/demo_files.rs`; modify `view/{shell,settings}.rs`, `drawing.rs`.

- A place to drop a file or to choose it. The answer is a large card in the colour of its word: a ring of 70 dots, one for each antivirus, with the number inside, the word and one sentence. Below, four facts: antivirus, Microsoft Defender, signature, where it comes from. Buttons: see it in its folder, see it in VirusTotal. A search for links, as in 2.9.
- The word is always written, so the colour is never the only sign.
- The demo has the four files of the mockup.

- [ ] Look at it in the demo: dark, light, Arabic, narrow, while it checks, without a key, with a problem
- [ ] Commit

### Task 6: the server

**Files:** create `server/{worker.js,limits.js,wrangler.toml,README.md}`, `server/test/*.test.js`; modify `.github/workflows/rust.yml`.

- `GET /file/<sha256>` with the header `X-Installation` (32 hexadecimal digits). Answers `{"known":true,"flagged":n,"asked":n,"first_seen":n}` or `{"known":false}`; 400, 404, 405, 429 with `{"error":"minute"|"day"|"yours"}`, 502 and 503.
- One Durable Object counts: 4 questions a minute and 480 a day for all, 20 a day for each installation, 60 a day for each IP address (kept as a hash with a secret). Counters are deleted after 8 days.
- Results are not kept until VirusTotal says that they may be: `KEEP_HOURS = 0`.

- [ ] Tests with a made-up VirusTotal: each answer, each limit, the key is never in an answer, nothing but a SHA-256 goes through
- [ ] Commit. It is not put on the Internet: that needs the owner's account and the permission of VirusTotal

### Task 7: texts, letter and tests on GitHub

- [ ] The new texts in `en`, `fr` and `ar`
- [ ] `design/virustotal-letter.md`: the letter in English, with a translation to Spanish, for the owner to send
- [ ] `docs/architecture.md` and `tests/Window3.Tests.ps1`: a clean file and a file that hides what it is, on the real window
- [ ] Everything green on GitHub, and the final review
