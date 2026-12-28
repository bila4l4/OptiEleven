# OptiEleven 3.0, step 3: the window, the administrator program and Optimize

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a WinUI window, without administrator rights, where the 42 active tweaks are seen, applied and undone through a small administrator program.

**Architecture:** `core` gets the messages, the pipe and the folders. `admin` connects to a pipe that the window makes, checks who is on the other side, and runs only actions of a fixed list. `app` reads the state of Windows by itself, and starts `admin` only for the first change.

**Tech Stack:** Rust 2024, `windows` 0.101, `windows-reactor` 0.101 (with the right-to-left patch), `serde_json`.

**Spec:** `design/2026-12-28-optieleven-3.md`. The look is the second mockup, approved by the owner on 2026-12-28.

## Global Constraints

- The window never runs as administrator and never writes to Windows by itself.
- The administrator program accepts no paths, commands or registry values from outside.
- On the owner's PC only `--demo` runs: a made-up system in memory, no pipe, no administrator program, no file written.
- Tests that write to Windows are `#[ignore = "changes Windows: only on GitHub runners"]` and check `GITHUB_ACTIONS`.
- Texts are Spanish in the code, through `t("...")`, and each one is in `en.json`, `fr.json` and `ar.json` of `OptiEleven/lang`. A test checks it.
- Before each commit: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- Nothing is pushed to `main`, tagged or released.

## Review Focus

1. The administrator program dies, or the person says no to Windows: the switch goes back and the row says why. The window never waits for ever.
2. Two quick presses on a switch, or one switch during "Apply all": each change runs once and in order.
3. Another program of the person starts `OptiEleven-Admin.exe` with a pipe of its own: it gets nothing, not even the token.
4. A tweak whose state cannot be read: it is shown as unknown, not as off.
5. A restore point that fails: the window asks before going on.

## Files

| File | What it has |
|---|---|
| `rs/core/src/link.rs` | `Request`, `Event`, the name of the pipe, reading and writing lines |
| `rs/core/src/pipe.rs` | The two ends of the pipe and who is on the other side |
| `rs/core/src/folders.rs` | Where everything is, `move_old_secure`, `open_data` |
| `rs/core/src/restore.rs` | The restore point |
| `rs/core/src/words.rs` | `Words`: the texts in the language of the person |
| `rs/admin/src/main.rs` | The administrator program |
| `rs/admin/src/work.rs` | What it does with each request, over `System`, so that it is tested without Windows |
| `rs/app/src/main.rs` | Start and `--demo` |
| `rs/app/src/state.rs` | The state of the window and what each message changes. No WinUI, fully tested |
| `rs/app/src/worker.rs` | The thread that reads Windows and speaks with the administrator program |
| `rs/app/src/view/` | `shell.rs`, `optimize.rs`, `history.rs`, `settings.rs`, `drawing.rs` |
| `rs/reactor/` | `windows-reactor` 0.101.0 with our patch, its licences and a note of what changed |

---

### Task 1: the messages

**Files:** create `rs/core/src/link.rs`, `rs/core/tests/link.rs`.

**Interfaces, produces:**
- `enum Request { Apply { ids: Vec<String> }, Undo { ids: Vec<String> }, GoOnWithoutPoint }`
- `enum Event { Ready { version: String, note: Option<String> }, Point, NoPoint { why: String }, Step { id: String }, Done { id: String, state: Option<bool>, error: Option<String>, reboot: bool }, End }`
- `fn send(to: &mut impl Write, message: &impl Serialize) -> io::Result<()>`, one JSON line; `fn receive<T: DeserializeOwned>(from: &mut impl BufRead) -> io::Result<Option<T>>`, `None` at the end
- `fn new_pipe_name() -> String` and `fn is_pipe_name(&str) -> bool`: `OptiEleven-` and 32 hexadecimal digits

- [ ] Tests: each message goes and comes back; a line over 64 KB, an unknown action and an unknown field are errors; `is_pipe_name` refuses `..\x`, `\\server\pipe\x`, capitals and one digit less.
- [ ] Run them: they fail. Write it. Run them: they pass. Commit.

### Task 2: the pipe, and who is on the other side

**Files:** create `rs/core/src/pipe.rs`, `rs/core/tests/pipe.rs`.

**Interfaces, produces:**
- `Listener::new(name: &str) -> Result<Listener>`: one instance, first of its name, only this machine, only this account, SYSTEM and Administrators
- `Listener::wait(self, limit: Duration) -> Result<Connection>`
- `connect(name: &str) -> Result<Connection>`: opened with identification only, so that the other side cannot act as us
- `Connection::other(&self) -> Result<Other>`, `struct Other { pub program: PathBuf, pub person: String }` (the SID), `Connection::split(self) -> (impl BufRead + Send, impl Write + Send)`

- [ ] Tests, in one process: a message crosses each way; `other()` is this program and this account; a second listener with the same name fails; `wait` ends with an error when nobody comes; reading ends when the other side closes.
- [ ] Fail, write, pass, commit.

### Task 3: the folders and what comes from older versions

**Files:** create `rs/core/src/folders.rs`, `rs/core/tests/folders.rs`; modify `rs/core/src/secure.rs`.

**Interfaces, produces:**
- `struct Folders { pub secure: PathBuf, pub data: PathBuf, pub user: PathBuf }`, `Folders::of_this_pc()` from Windows, never from environment variables
- `move_old_secure(old: &Path, new: &Path) -> Result<Option<String>>`: the rules of `Move-OldSecure` of 2.9, with its texts
- `open_data(path: &Path) -> Result<Option<String>>`: the rules of `Protect-Data` of 2.9 for `lang.txt`, `theme.txt`, `window.txt`, `pro.txt`, `warning.ok`, `history.jsonl` and `games.json`

- [ ] Tests on a temporary folder, runner only when they change owners: an old folder with copies is moved whole; both with something, not mixed and a note; a folder of another account, set aside and the history written again without the lines that are not ours; a link is not followed.
- [ ] Fail, write, pass, commit.

### Task 4: the restore point

**Files:** create `rs/core/src/restore.rs`; modify `rs/core/src/system.rs`, `fake.rs`, `real.rs`.

**Interfaces, produces:** `System::restore_point(&mut self) -> Result<()>`; `restore::once_a_day(sys, today: &str) -> Result<bool>`, which keeps the date in `HKLM:\SOFTWARE\OptiEleven`, value `RestorePoint`, only when it worked.

- [ ] Tests with `FakeSystem`: the first of the day makes one, the second does not, one that fails is tried again. Runner: a real one, or an error with a reason.
- [ ] Fail, write, pass, commit.

### Task 5: the administrator program

**Files:** create `rs/admin/Cargo.toml`, `rs/admin/src/{main,work}.rs`, `rs/admin/tests/work.rs`, manifest `requireAdministrator`; modify `rs/Cargo.toml`, `rs/core/src/engine.rs`.

**Interfaces:**
- Consumes Tasks 1 to 4 and `engine::run`.
- Produces `Work { sys, store, history, catalog, today, specials }` and `fn answer(&mut self, request: Request, say: &mut dyn FnMut(Event))`.

- [ ] Tests with `FakeSystem`: apply gives `Point`, `Step`, `Done` with the new state, `End`; one that fails does not stop the rest; an id that is not in the catalogue, or retired and applied, gives an error and changes nothing; without a point it says `NoPoint` and changes nothing until `GoOnWithoutPoint`, which only repeats the request that waited; `changes` of `app-xbox` has the line of `app-xbox-popup`.
- [ ] `main`: only one argument, the name of the pipe. It connects, and goes on only if the other side is `OptiEleven.exe` of its own folder. `person` is the account of the window. It drops the environment and looks for DLLs only in System32 before anything else. It ends when the pipe closes.
- [ ] Fail, write, pass, commit.

### Task 6: the texts

**Files:** create `rs/core/src/words.rs`, `rs/core/tests/words.rs`.

**Interfaces, produces:** `Words::load(folder: &Path, language: &str) -> Words`; `Words::t(&self, spanish: &str) -> String`; `Words::of(&self, text: &Text) -> String` for the names of the tweaks; `fn language(saved: Option<&str>, windows: &str) -> &'static str` (`es`, `en`, `fr`, `ar`; any other is `en`).

- [ ] Tests: a text in each language, one that is missing stays in Spanish, patterns with `{0}`; every `t("...")` of `rs/app/src` is in the three files.
- [ ] Fail, write, pass, commit.

### Task 7: the state of the window

**Files:** create `rs/app/src/{state,worker}.rs`, `rs/app/tests/state.rs`.

**Interfaces, produces:**
- `State::new(tweaks, words)`, `State::update(&mut self, message: Message) -> Vec<Order>`, where `Order` is what the worker must do
- `Row { id, name, summary, on: Option<bool>, busy: bool, problem: Option<String>, drawing: Drawing }`
- Tabs: Recommended (the ones with `recommended`), Performance (Rendimiento, Servicios, Interfaz, Actualizaciones), Games and latency (Juegos, Latencia), Privacy and apps (Privacidad, Apps)

- [ ] Tests: the five points of Review Focus that belong here; "Apply all" asks and lists; one without undo asks; Undo of the notice sends the reverse; the search finds without accents and in any language of the catalogue.
- [ ] Fail, write, pass, commit.

### Task 8: the window

**Files:** create `rs/reactor/`, `rs/app/Cargo.toml`, `rs/app/build.rs`, `rs/app/src/main.rs`, `rs/app/src/view/*.rs`.

- [ ] Title bar with the search, menu, page, corner notice with the steps, our dialogs. Teal or the accent of Windows. Light, dark or as Windows.
- [ ] Optimize: tabs, "N recommended", rows with drawing, switch, ring while busy, the reason under the row when it fails.
- [ ] History: by day, with Undo while there is a copy. Settings: theme, colour, language.
- [ ] `--demo` opens it with `FakeSystem`. See it on the owner's PC, light, dark, narrow and Arabic. Commit.

### Task 9: all together, on GitHub

**Files:** modify `.github/workflows/rust.yml`, `docs/architecture.md`; create `tests/Window3.Tests.ps1`.

- [ ] Job `window`: build with the runtime inside, open the real window without `--demo`, press a switch with UI Automation, check the registry, press Undo, check it again. Also: `OptiEleven-Admin.exe` with a pipe of another program ends without an answer.
- [ ] Measure memory and time to open, and the same for 2.9 on the same machine. Write both in the design.
- [ ] Architecture and security notes. Commit.

## After this plan

- The tab **Startup** of Optimize: reading and changing what opens with Windows is its own piece of `core`.
- The task that starts `OptiEleven-Admin.exe` without a question, together with the installer (step 8). Until then Windows asks once each time the window makes its first change.
