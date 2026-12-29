# Step 6 of OptiEleven 3.0: Check my PC, with the AI

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a page that reads the PC, joins what it finds into few points (at risk, can be better, is fine), gives each one its fix, and lets an AI explain them and answer questions.

**Architecture:** `core::check` has the facts, the rules that join them (no Windows, no network), the reading of Windows, and the text for the AI. `app::check` is the state of the page and `app::doctor` its thread. The administrator program gets two new closed requests: Microsoft Defender, and a program that starts with Windows. `server/` gets `POST /check`.

**Tech Stack:** Rust 2024, `windows` 0.101 (WMI, event log, DXGI, D3DKMT, WinHTTP), WinUI through `rs/reactor`; the server is plain JavaScript on Cloudflare Workers AI, tested with `node --test`.

**Spec:** `design/2026-12-28-optieleven-3.md`, "Check my PC" and "Server".

## Global constraints

- Reading changes nothing and needs no administrator. What could not be read is never called fine.
- The clever part is in the PC and works without network. The AI only orders and explains.
- The AI has no tools. An answer that names a point that does not exist is dropped, and nothing changes until the person presses a button.
- What is sent has no user name, PC name, folders, serial numbers or IP address. **See what is sent** shows exactly the same text. It is sent only after the person agrees.
- Server: 2 reports and 10 questions a week for each PC, a limit for each address, a daily total under the free amount. No free instructions. Reports and questions are not kept.
- The Claude key is kept with DPAPI and never written in a log, an error or the history.
- Fixes come from a closed list. The administrator program checks them again and trusts nothing of the window.
- Texts are in Spanish in the code, and in `en`, `fr` and `ar`. Little text.
- On the owner's PC only the demo window runs. Fixes run only on GitHub.

## Review focus

- A part of Windows does not answer, or takes a minute (WMI broken, event log off): the rest of the report comes out, and the page says what could not be read.
- A name written by somebody else (a program, a disk, a file) carries instructions for the AI, hidden characters or the user name.
- The person starts another check, or asks again, while the first is running: old answers do not land on the new report.
- The clock is wrong, or a driver has a made-up date (2006): no point says that something is old.
- Another antivirus is installed: nothing says that Defender is off, or that the firewall is.

## The points

Three levels: **Risk**, **Better**, **Fine**. One cause is one point: what a point explains is not said again by another.

| Point | Level | When | Fix |
|---|---|---|---|
| `disk-N` | Risk | The disk says it is failing, or has 3 or more read errors in 30 days. Takes the restarts with a disk code and, if it is the disk of Windows, the power cuts | Steps |
| `threats` | Risk | Defender has a threat that is still active | Quick scan |
| `antivirus` | Risk | No antivirus is on | Turn Defender on |
| `odd-N` | Risk | A file that hides what it is, or that has the name of a part of Windows and is elsewhere; Better when it only starts from a temporary folder or has no signature | Check a file |
| `support` | Risk | This version of Windows no longer gets security fixes (Home and Pro only) | Windows Update |
| `updates` | Risk | 45 days or more without an update; Better when it waits for a restart and the PC has been on for 7 days | Windows Update |
| `signatures` | Better | Defender is on and its list is more than 3 days old | Update Defender |
| `firewall` | Risk | The firewall is off in the network in use and there is no other antivirus | Windows Security |
| `graphics` | Risk | 2 or more failures of the graphics card. Takes the old driver | Page of the maker |
| `memory-errors` | Risk | A blue screen with a memory code | Steps |
| `hardware` | Risk | A hardware error that Windows could not correct | Steps |
| `power` | Risk | 3 or more power cuts | Steps |
| `restarts` | Better | Blue screens with another code | Optional updates |
| `heat` | Risk | The graphics card is at 90 °C or more | Steps |
| `space-X` | Risk | Less than 5 GB in the disk of Windows; Better with less than 10 % and 50 GB. Says so of the slow start or the failed updates only here | Storage |
| `driver` | Better | The driver of the graphics card is more than 12 months old | Page of the maker |
| `ram-speed` | Better | Desktop memory under 95 % of what it is sold at | Steps |
| `ram-one` | Better | One stick, in a PC that is not a laptop with soldered memory | Steps |
| `ram-full` | Better | Windows ran out of memory | Steps |
| `screen-N` | Better | It goes under its best refresh rate | Display |
| `cable` | Better | A tower with its own card and the screen plugged in the board | Steps |
| `slow-disk` | Better | Windows is in a hard disk | Steps |
| `startup-gone` | Better | A program that starts with Windows no longer exists | Turn it off |
| `startup-many` | Better | More than 12 programs start with Windows | Startup apps |
| `device` | Better | A device has no driver, or it fails (not the ones that somebody turned off) | Optional updates |
| `app-N` | Better | A program failed 3 times or more; at most 3 programs | Steps |
| `battery` | Better | It keeps less than 70 % of what it had when new | Steps |
| `network` | Better | The cable goes at 100 Mb/s or less | Steps |
| `tweaks` | Better | Recommended settings not applied | Apply them |
| `cpu`, `gpu`, `ram`, `disk`, `screen`, `windows` | Fine | It was read and nothing above speaks of it | None |

Versions of Windows 11 and the last day of support for Home and Pro (Microsoft, looked at on 2026-12-29): 22621 2024-10-08, 22631 2025-11-11, 26100 2026-10-13, 26200 2027-10-12. A build that is not in the list says nothing.

## Tasks

### Task 1: the facts and the rules

**Files:** create `rs/core/src/check/{mod,facts,rules,events,startup}.rs`, `rs/core/tests/check.rs`; modify `rs/core/src/lib.rs`.

**Produces:**
- `facts::Facts` (every field an `Option` or a list; `Facts::default()` = nothing could be read)
- `rules::report(&Facts) -> Report`; `Report { points: Vec<Point>, unread: Vec<Part> }`; `Point { key: String, part: Part, level: Level, title: Phrase, text: Vec<Phrase>, fix: Option<Fix> }`; `Phrase { text: &'static str, parts: Vec<String> }`; `Part { Cpu, Ram, Gpu, Disk(u32), Screen, Windows }`
- `Fix { Defender(DefenderJob), Startup { from, name }, File(PathBuf), Open(Place), Site(Maker), Steps(&'static [&'static str]), Tweaks }`
- `events::read(&[Event], now) -> Crashes`; `startup::{program, is_off, is_gone}`; `rules::rated(part_number) -> Option<u32>`

- [ ] Write the tests: ten made-up PCs, each with its exact list of keys and levels (healthy tower; disk that fails and restarts; graphics card that hangs with an old driver; no antivirus; other antivirus with the firewall off; laptop with old battery; slow memory with one stick; Windows without support and full disk; odd files and dead startup; nothing could be read). One test for each limit of the table.
- [ ] Run them, see them fail, write the rules, see them pass. Commit.

### Task 2: reading Windows

**Files:** create `rs/core/src/check/{read,odd,heat}.rs`; modify `rs/core/src/wmi.rs` (`all`), `rs/core/Cargo.toml`.

**Produces:** `read::read(looked: &(dyn Fn(Part) + Sync)) -> Facts`. Each group in its own thread; one that has not answered in 20 s counts as not read, and does not hold the rest.

- [ ] Tests of the pure parts (`odd::why`, dates of WMI, disk number of an event). Test that reads this PC and only checks that it makes sense. Commit.

### Task 3: the two requests of the administrator program

**Files:** modify `rs/core/src/link.rs`, `rs/admin/src/work.rs`, `rs/core/src/system.rs`, `real.rs`, `fake.rs`; create `rs/core/src/check/fixes.rs`.

**Produces:** `Request::Defender { job }` with `DefenderJob { On, Update, Scan }`; `Request::Startup { from, name, on }`; `fixes::startup(from, name) -> Option<Tweak>`, as `games::settings::priority` does, with its undo copy and its line in the history.

- [ ] Tests: an unknown name is refused, one that is still there is not turned off as dead, undo gives back what there was, Defender that does not turn on says so. Commit.

### Task 4: the AI

**Files:** create `rs/core/src/check/ai.rs`, `rs/app/src/claude.rs`, `server/check.js`, `server/instructions.js`; modify `rs/app/src/{net,key}.rs`, `server/{worker,limits,answer}.js`, `server/wrangler.toml`, `server/README.md`, `server/test/server.test.js`.

**Produces:** `ai::sent(&Report, &Facts, &Words, question, private: &[String]) -> String`; `ai::answer(text, &Report) -> Option<Answer>`; `Answer { summary, answer, order: Vec<(key, why)> }`; `claude::ask(key, model, sent) -> Result<String, Trouble>`; `POST /check`.

- [ ] Tests: no private name in what is sent, also inside a name of a program; a key that does not exist is dropped; an answer cut or of another shape is nothing; the limits of a week, of an address and of the day; a body with more fields, too long or with another language is refused; an answer of the model that is not JSON is a 503; the instructions of the app and of the server are the same. Commit.

### Task 5: the page

**Files:** create `rs/app/src/{check,doctor,demo_check}.rs`, `rs/app/src/view/{check,pc}.rs`; modify `rs/app/src/{state,worker,this_pc,main,lib,demo}.rs`, `rs/app/src/view/{shell,settings,mod}.rs`.

The drawing of the PC (tower or laptop) with its parts lights up one by one while they are read. A part opens its point. The points are beside it, or below when the window is narrow. Under them, the question for the AI.

- [ ] Tests of the state: the order of the points, one open at a time, an old answer does not land on a new check, each fix gives its order, the AI needs the yes, the AI changes the order and never the level. Look at the demo window: light, dark, narrow, large text, Arabic. Commit.

### Task 6: texts, tests of the window, documents

**Files:** `OptiEleven/lang/{en,fr,ar}.json`, `tests/Window3.Tests.ps1`, `.github/workflows/rust.yml`, `docs/architecture.md`, the design.

- [ ] Everything green on GitHub, with the two requests of the administrator program tried there on a real Windows. Review of the whole change against this plan. Commit.
