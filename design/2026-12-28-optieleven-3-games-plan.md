# Games of OptiEleven 3.0: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task by task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** a place in the window with a cover for each game, a plain answer about whether this PC can run it and at what quality, a search over the Steam store, and the settings of each game.

**Architecture:** `core::games` reads requirements, orders parts, answers, and finds games; it has no network and no window. The app adds a second thread for games (`shelf`), because the network and the pictures must not wait for changes to Windows, nor the other way round. What needs administrator rights is one more request of the administrator program, with the bare name of a program.

**Tech stack:** Rust 2024, the `windows` crate (WinHTTP, WIC, DXGI), `windows-reactor`. No new dependency.

**Spec:** `design/2026-12-28-optieleven-3.md`, sections "Games" and "The look".

## Global constraints

- Nothing goes to the network until the person allows the connection to Steam. The choice of 2.9 (`canrun.txt`) counts. The hardware is never sent, and nothing that identifies the PC.
- Only `https`, only `store.steampowered.com` and the pictures of `*.steamstatic.com`, no redirects, no cookies, with a limit of size and of time.
- What comes from the network is data: cleaned, cut, and never used as a path or a command.
- No invented FPS. The answer is called an estimate.
- A part that is not in the table is "not known", never a guess.
- Texts in Spanish in the code, translated in `OptiEleven/lang/{en,fr,ar}.json`.
- On the owner's PC only `--demo` runs. What writes to Windows is tested on GitHub.
- The table of parts is ours. It is checked against what the studios call equivalent in their own requirements, not copied from a benchmark site.

## Not in this plan

- Measuring FPS and the game session: they are tools of 2.9 and come with step 7.
- Covers from Epic and GOG: those games get their picture from Steam if they are there, or a drawing of ours.

## The answer

Levels are points where a GTX 1060 of 6 GB is 100, and for processors a Core i7-6700 is about 100. If a studio names several parts, the one of the same brand as this PC counts; without one, the lowest.

| This PC against what is asked | Graphics card | Processor | Memory |
|---|---|---|---|
| under 85 % of the minimum (memory: 95 %) | not enough | not enough | not enough |
| from the minimum | Low | Medium | Medium |
| from the middle point (geometric) | Medium | High | Medium |
| from 90 % of the recommended (memory: 95 %) | High | does not limit | does not limit |
| from 160 % of the recommended | Very high | does not limit | does not limit |

If there is no recommended card, the steps are 1.4, 2.2 and 3.5 times the minimum. The answer is the lowest of the parts, and that part is the one that holds it back. Video memory under the minimum leaves Low. An older Windows than asked is "not enough". Disk space never changes the quality: it is a notice. Without a known graphics card there is no answer about quality, only the parts that are known; without a known processor the answer says that it does not count.

A game that asks for a graphics card only by its memory is compared by memory: 1, 2 and 4 times give Medium, High and Very high. This is for old and small games, which do not name a card.

## Review focus

1. Requirements with several names in one line, with ® and ™, `/`, `|`, "or", bare numbers after a name ("GTX 970 / 1060"): every one is recognised.
2. A laptop: "Laptop GPU", "M", and the generic "AMD Radeon(TM) Graphics", which only says something through the processor.
3. Steam moved, uninstalled, with a library in a disk that is not there, or with a cover that is not an image: the game is there with a drawing.
4. No network, a slow answer, 429, a game without requirements, a game that is not sold: a sentence, and the window goes on.
5. The person changes page or searches again while an answer is coming: the old answer does not cover the new one.

## Files

| File | What it does |
|---|---|
| `rs/core/src/games/requirements.rs` | HTML of the store to text, and text to `Needs` |
| `rs/core/src/games/parts.rs` | names of cards and processors to points |
| `rs/core/src/games/answer.rs` | `Pc` against `Asks`: the answer |
| `rs/core/src/games/steam.rs` | addresses and answers of the store |
| `rs/core/src/games/known.rs`, `known.json` | the five games that are not on Steam |
| `rs/core/src/games/library.rs` | games and covers on this PC |
| `rs/core/src/games/pc.rs` | the parts of this PC |
| `rs/core/src/games/settings.rs` | graphics card, full screen and priority of a game |
| `rs/app/src/{net,picture,shelf,games}.rs` | network, thumbnails, the thread, the state |
| `rs/app/src/view/games.rs` | the grid and the page of a game |

### Task 1: requirements

**Produces:** `clean(html: &str) -> String`; `split(text: &str) -> (String, String)`; `Needs { ram, disk, vram: Option<u64>, windows: Option<u32>, cpu, gpu: Option<String> }`; `read(text: &str) -> Needs`.

- [x] Tests in `rs/core/tests/requirements.rs`: the cases of `tests/CanRun.Tests.ps1` about reading (titles in English and Spanish, thousands, "60 SSD GB", "(4GB+ of VRAM)", XP to 11, the paragraph without labels, script and style blocks, control characters, limits of 64 KB, 4000 and 200 characters).
- [x] RED, implement with `regex-lite` and forward-only searches, GREEN, commit.

### Task 2: parts and answer

**Produces:** `Brand`; `gpu(name: &str) -> Option<Gpu { points, brand, integrated }>`; `gpus(text) -> Vec<Gpu>`; `cpu(name) -> Option<Cpu { points, brand }>`; `cpus(text) -> Vec<Cpu>`; `graphics_of(cpu: &str) -> Option<Gpu>` for generic names; `Pc { gpu: String, vram, cpu: String, ram, build }`; `Asks { min: Needs, rec: Option<Needs> }`; `answer(&Pc, &Asks) -> Answer { quality: Option<Quality>, limit: Option<Part>, parts: Vec<Line>, notes }`; `Quality::{NotEnough, Low, Medium, High, VeryHigh}`.

- [x] Tests in `rs/core/tests/parts.rs`: order inside each family; laptop under desktop; the fixture `requirements.json` (what 32 games ask, processor and graphics card only): every named model is recognised, and the cards that a studio calls equivalent are within a factor of 1.75.
- [x] Tests in `rs/core/tests/answer.rs`: each line of the table above, the unknown parts, the memory-only games, the old Windows, integrated graphics.
- [x] RED, implement, GREEN, commit.

### Task 3: the store and the known games

**Produces:** `search_url(&str) -> Option<String>`, `details_url(u32)`, `store_url(u32)`, `cover_url(u32)`, `is_allowed(&str) -> bool`, `read_search(&str) -> Vec<Found { id, name }>`, `read_details(&str, u32) -> Option<Details { name, picture: Option<String>, asks: Option<Asks>, text }>`; `known() -> Vec<Known { id, name, link, asks }>`.

- [x] Tests in `rs/core/tests/steam.rs`, from the cases of 2.9 plus a picture from another host.
- [x] Test: each known game has a link of its own maker, a minimum and a recommended, and all its parts are recognised.
- [x] RED, implement, GREEN, commit.

### Task 4: this PC and its games

**Produces:** `library::find(&Places) -> Vec<Game { id: String, name, store: Store, steam: Option<u32>, exe: Option<PathBuf>, folder, cover: Option<PathBuf>, by_hand: bool }>`, where `Places` holds the folders so that tests can make them; `pc::read() -> Pc`; `settings::{gpu_value, fso_value, priority(program) -> Option<Tweak>}`; `Request::Priority { program, on }`.

- [x] Tests in `rs/core/tests/library.rs` with made-up folders of Steam (the three ways in which it has kept covers), Epic and GOG, a library that is not there, a `..` in a manifest, a program inside Windows.
- [x] Tests of the settings: the rest of the value stays, off puts back what the person had; in the administrator program a name with a path, a wildcard or of a program of Windows is refused.
- [x] RED, implement, GREEN, commit.

### Task 5: network, pictures and the thread

**Produces:** `net::get(url, most) -> Result<Vec<u8>, NetError>`; `picture::thumbnail(bytes, width, height) -> Option<Picture { image, color }>`; `trait Shelf { fn list; fn picture; fn details; fn search; fn set; … }`, `shelf::start`.

- [x] Tests: `net` refuses an address that is not allowed before any connection; `picture` with a made-up image, with text instead of an image, and with one of 20000 points on a side.
- [x] One ignored test, for GitHub, that asks the real store for a game and its cover.
- [x] RED, implement, GREEN, commit.

### Task 6: the state

**Produces:** `Page::Games`; `GameMessage`, `GameOrder`; `State::games()`; the permission in `Settings::steam: Option<bool>`; `Dialog::AskSteam`, `Dialog::RemoveGame`.

- [x] Tests in `rs/app/tests/games.rs`: nothing is asked without permission; the choice of 2.9 counts; the page of the game answers; an old answer is dropped; the games are in the search of the title bar; the settings of a game, their Undo and a failure; one request at a time, and what the person asks for goes first.
- [x] RED, implement, GREEN, commit.

### Task 7: the pages

- [x] The grid (cover, name, four bars and their word), the search, the page of a game (picture and its colour, answer, what holds it back, a bar for each part, requirements folded, settings), the made-up games of `--demo`, the switch in Settings.
- [x] Look at it: dark, light, Arabic, narrow, without games, without network. Commit.

### Task 8: finish

- [x] Texts in four languages; `tests/Window3.Tests.ps1` with a made-up Steam on GitHub: the game is found, its setting is written and undone in the real registry, also the priority.
- [x] Memory with forty covers against the window without them. If it is more than 40 MB, the covers get smaller. *Measured with 46 covers: 13 MB more on opening the page and 55 MB after going through all of them. Smaller covers would look bad and save little, so the covers are in rows that only exist while they are seen, and Windows gets the memory back little by little.*
- [x] `docs/architecture.md`, the design, final review with one fix pass.
