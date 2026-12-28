# OptiEleven 3.0 engine: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** a Rust library that checks, applies and undoes the 63 tweaks with the same results as the PowerShell engine of 2.9.0, and reads the undo copies that 2.4 to 2.9 left.

**Architecture:** the engine talks to Windows only through the trait `System`. Tests use `FakeSystem`, in memory, so they can run on the owner's PC. `RealSystem` calls Windows, and the tests that write with it run only on GitHub runners.

**Tech stack:** Rust stable, edition 2024. `serde`, `serde_json` (feature `preserve_order`), the `windows` crate, `tempfile` for tests. Nothing else without a reason in the commit.

**Spec:** `design/2026-12-28-optieleven-3.md`, step 2 of "Order of the work". Behaviour not written here is that of `OptiEleven/OptiEleven.ps1` at tag `v2.9.0`; each task names the functions it replaces.

**Not in this plan:** the pipe, the administrator program, restore points and the window (step 3).

## Global constraints

- On the owner's PC: never run the app, its tweaks, installers or updates, and never write to the registry, services or scheduled tasks. Every test that does is marked `#[ignore = "changes Windows: only on GitHub runners"]`.
- No push, tag or release without the owner's yes. Until then, "runner" steps stay pending and are reported as not run.
- The 63 `.tweak.json` files, `lang/*.json` and the format of `backup.json` and `history.jsonl` stay as they are. 2.9.0 must be able to read what 3.0 writes, because the updater can go back to it.
- Messages for people are written in Spanish and go into `en.json`, `fr.json` and `ar.json`. Logs have no keys, serials or account names.
- No PowerShell. Windows programs (`powercfg.exe`, `sc.exe`) are started by full path from `GetSystemDirectoryW`, never through `PATH`.
- Commands: `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass before each commit, run in `rs/`.

## Review focus

1. A `backup.json` with entries that 3.0 does not know (a tweak from another version). They must still be there after 3.0 saves. Task 3.
2. DWORD values above `0x7FFFFFFF`. PowerShell stores them as negative numbers (`perf-netthrottle` uses `"-1"`). Undo must write the same 32 bits. Task 2.
3. Applying stops halfway (a service refuses). The first undo copy must stay, and a second attempt must not replace it with half-changed values. Task 4.
4. A `backup.json` edited to point to another key. Undo must skip it and say so. Task 4.
5. Two programs saving at once (the window and the icon). Neither may lose the other's copy. Task 3.

## Files

| File | Job |
|---|---|
| `rs/Cargo.toml` | Workspace: members, shared versions, release profile (`lto = "thin"`, `strip = true`, `panic = "abort"`) |
| `rs/core/Cargo.toml` | Package `optieleven-core`, library `optieleven_core` |
| `rs/core/src/catalog.rs` | Reads the `.tweak.json` files |
| `rs/core/src/system.rs` | `System`, its types, and `FakeSystem` (feature `fake`) |
| `rs/core/src/windows.rs` | `RealSystem` |
| `rs/core/src/store.rs` | `backup.json` |
| `rs/core/src/engine.rs` | Check, apply, undo, list of changes |
| `rs/core/src/history.rs` | `history.jsonl` |
| `rs/core/src/secure.rs` | The protected folder |
| `rs/core/src/special/*.rs` | The 17 `.tweak.ps1`, grouped: `power.rs`, `devices.rs`, `apps.rs`, `misc.rs` |
| `rs/core/tests/*.rs` | One file per task |
| `rs/core/tests/data/backup-29.json` | A copy as Windows PowerShell 5.1 writes it, with its byte order mark |
| `.gitignore` | Add `rs/target/` |

---

### Task 1: the catalogue

Replaces `Import-Tweaks`, `RegV`, `SvcV`, `Select-LiveTweaks`.

**Interfaces, produces:**

```rust
pub enum Risk { Safe, Moderate, Advanced }        // unknown = error
pub enum StartType { Auto, Delayed, Manual, Disabled }
pub struct RegAction { pub path: String, pub name: String, pub value: serde_json::Value, pub kind: Kind, pub default: Option<serde_json::Value> }
pub struct ServiceAction { pub name: String, pub start: StartType, pub default: StartType }
#[derive(Default)] pub struct Actions { pub reg: Vec<RegAction>, pub services: Vec<ServiceAction>, pub tasks: Vec<String> }
pub struct Tweak { pub id: String, pub category: String, pub order: i32, pub risk: Risk, pub name: Text, pub summary: Text, pub details: Option<Text>,
    pub presets: Vec<String>, pub reboot: bool, pub reversible: bool, pub retired: Option<Text>, pub per_user: bool,
    pub actions: Actions, pub undo_only: Actions, pub special: Option<String> }   // special = file name of `script`
pub struct Text(pub std::collections::BTreeMap<String, String>);  // language -> text
pub struct Catalog { pub tweaks: Vec<Tweak>, pub problems: Vec<String> }
pub fn load(dir: &std::path::Path) -> Catalog
```

`Kind` comes from Task 2 and is created here as an enum with `DWord, QWord, String, ExpandString, MultiString, Binary`.

- [x] Test `loads_the_63_files`: `problems` is empty; 63 tweaks; 21 retired; 122 registry actions, 34 services and 22 tasks, counting `undo_only`; 5 actions in `undo_only`; 17 with `special`; the order equals sorting by `order`.
- [x] Test `one_bad_file_does_not_stop_the_rest`: a folder with one good file, one with no `risk`, one with an unknown risk, one with a repeated id and one with `"script": "..\\x.ps1"` gives 1 tweak and 4 problems.
- [x] Test `per_user`: `ui-ext` is per user because its keys are in `HKCU`; `priv-telemetry` is not. The four tweaks whose script sets `PerUser` (`app-onedrive`, `app-xbox`, `ui-context`, `game-windowed`) are in a fixed list in `catalog.rs` and give `per_user = true`.
- [x] Run `cargo test -p optieleven-core --test catalog`: fails. Write `load`. Run again: passes.
- [x] Commit `Rust workspace and the catalogue of tweaks`.

### Task 2: talking to Windows

Replaces `Open-RegKey`, `Get-RegState`, `Set-RegValue`, `Remove-RegValue`, `Get-SvcState`, `Set-SvcStart`, `Get-TaskState`, `Set-TaskEnabled`.

**Interfaces, produces:**

```rust
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)] #[serde(rename_all = "PascalCase")]
pub struct RegState { pub path: String, pub name: String, pub exists: bool, pub value: serde_json::Value, pub kind: Option<Kind> }
#[derive(...same)] pub struct ServiceState { pub name: String, pub start: i32, pub delayed: bool }
#[derive(...same)] pub struct TaskState { pub task: String, pub enabled: bool }
pub type Result<T> = std::result::Result<T, Error>;
pub struct Error { pub message: String, pub code: Option<i32> }   // message in Spanish, ready for `T`
pub trait System {
    fn reg(&self, path: &str, name: &str) -> Result<RegState>;     // a missing key or value: exists = false
    fn set_reg(&mut self, path: &str, name: &str, value: &serde_json::Value, kind: Kind) -> Result<()>;  // makes the key
    fn delete_reg(&mut self, path: &str, name: &str) -> Result<()>;  // missing: Ok
    fn service(&self, name: &str) -> Result<Option<ServiceState>>;
    fn set_service(&mut self, name: &str, start: i32, delayed: bool) -> Result<()>;
    fn task(&self, path: &str) -> Result<Option<TaskState>>;
    fn set_task(&mut self, path: &str, enabled: bool) -> Result<()>;
    fn run(&mut self, program: &str, args: &[&str]) -> Result<(i32, String)>;  // a program of System32, no window
    fn log(&mut self, level: Level, text: &str);
}
pub fn same_value(state: &RegState, wanted: &serde_json::Value) -> bool
pub struct FakeSystem { .. }   // public maps, `fail_on: HashSet<String>` and `calls: Vec<String>`
pub struct RealSystem { .. }
```

Paths keep the PowerShell form (`HKLM:\...`, `HKCU:\...`), because the undo copies have it. An access error is an error, never "does not exist". `set_service` with 4 also stops the service, and with 2 starts it; neither failing to stop nor failing to start is an error, as in 2.9.

- [x] Test `dword_minus_one`: `set_reg` with `"-1"` and with `-1` as `DWord` both store 32 bits `0xFFFFFFFF`, and reading gives the JSON number `-1`.
- [x] Test `same_value_like_powershell`: number `1` equals text `"1"`; `"Deny"` equals `"deny"`; a value that does not exist equals nothing.
- [x] Test `state_json`: a `RegState` for a missing value serializes exactly to `{"Path":"HKLM:\\SOFTWARE\\A","Name":"N","Exists":false,"Value":null,"Kind":null}`.
- [x] Run: fails. Write the types, `FakeSystem` and `same_value`. Run: passes. Commit `The door to Windows, with a fake one for tests`.
- [x] Test, read only, `reads_this_pc`: `HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion`, `CurrentBuild` exists with kind `String`; the service `EventLog` exists; a service `OptiEleven-None` gives `None`.
- [x] Tests for runners only: each of the six kinds goes to `HKCU:\Software\OptiEleven-Test\<random>` and comes back equal; a task made by the test is turned off and on.
- [x] Write `RealSystem` with the registry, Service Control Manager and Task Scheduler interfaces of the `windows` crate. Run the read-only tests: pass. Commit `The real door to Windows`.

### Task 3: undo copies

Replaces `Read-Store`, `Write-Store`, `Sync-Store`, `Get-Backup`, `Save-Backup`, `Remove-Backup`.

**Interfaces, consumes:** the state types of Task 2. **Produces:**

```rust
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)] #[serde(rename_all = "PascalCase")]
pub struct Backup { pub time: String, pub reg: Vec<RegState>, #[serde(rename = "Svc")] pub services: Vec<ServiceState>,
    #[serde(rename = "Task")] pub tasks: Vec<TaskState>, pub custom: serde_json::Value }
pub struct Store { .. }
impl Store {
    pub fn open(file: &Path) -> Result<Store>;            // no file: empty store
    pub fn get(&self, id: &str) -> Option<Backup>;
    pub fn has(&self, id: &str) -> bool;
    pub fn save(&mut self, id: &str, backup: &Backup) -> Result<()>;
    pub fn remove(&mut self, id: &str) -> Result<()>;
}
```

Inside, the store is a `serde_json::Map`, so what it does not know is kept. `save` and `remove` take a lock file next to it (`backup.json.lock`, opened without sharing, up to 5 s), read the file again, change one entry, write `backup.json.tmp`, flush it to disk and swap it with `ReplaceFileW`, leaving `backup.json.bak`. A list with one element may come as a single object: accept both. 2.9 does not know the lock, which is the same risk it has today.

- [x] Make `backup-29.json` with Windows PowerShell 5.1 (`ConvertTo-Json -Depth 8 | Set-Content -Encoding UTF8`): one tweak with registry, service and task states, one with `Custom.States`, one unknown id `future-tweak`, and the values `-1`, `[1,2]` as Binary, `["x"]` as MultiString and `5000000000` as QWord.
- [x] Test `reads_a_copy_of_29`: every value above is read with its kind.
- [x] Test `keeps_what_it_does_not_know`: after `save("priv-ads", ..)` and `remove("priv-ads")`, the file has the same JSON as at the start, `future-tweak` included.
- [x] Test `damaged_file`: half a file gives an empty store, a copy `backup.json.corrupt-<date>` with the same bytes, and saving works. If the copy cannot be made, `save` fails and the damaged file is not touched.
- [x] Test `two_programs`: two `Store` opened on one file save 50 different ids each from two threads; 100 are there at the end.
- [x] Run: fails. Write it. Run: passes. Commit `Undo copies, in the format of 2.9`.

### Task 4: check, apply and undo

Replaces `Test-Tweak`, `Invoke-ApplyTweak`, `Get-AllowedBackup`, `Invoke-RevertTweak`, `Get-TweakDiff`, `Get-ChangeList`.

**Interfaces, consumes:** Tasks 1 to 3. **Produces:**

```rust
pub struct Change { pub what: String, pub before: String, pub after: String }
pub trait Special {   // what a `.tweak.ps1` did
    fn check(&self, sys: &dyn System, backup: Option<&Backup>) -> Result<Option<bool>>;
    fn backup(&self, sys: &dyn System) -> Result<serde_json::Value> { Ok(serde_json::Value::Null) }
    fn apply(&self, sys: &mut dyn System, custom: &mut serde_json::Value) -> Result<()>;
    fn revert(&self, sys: &mut dyn System, backup: Option<&Backup>) -> Result<()>;
    fn changes(&self, sys: &dyn System, backup: Option<&Backup>, undo: bool) -> Vec<Change> { vec![] }
}
pub struct Engine<'a> { pub sys: &'a mut dyn System, pub store: &'a mut Store, pub other_account: bool, pub now: fn() -> String }
impl Engine<'_> {
    pub fn check(&self, t: &Tweak) -> Result<Option<bool>>;      // None = does not apply to this PC
    pub fn changes(&self, t: &Tweak, undo: bool) -> Result<Vec<Change>>;
    pub fn apply(&mut self, t: &Tweak) -> Result<()>;
    pub fn undo(&mut self, t: &Tweak) -> Result<()>;
}
```

Order in `apply`: copy first, saved to disk, then registry, services, tasks, special. An existing copy is never replaced. After the special part, the copy is saved again even if it failed. Order in `undo`: special first, then only what `t.actions` and `t.undo_only` name, comparing without upper and lower case, then the copy is deleted. A start type outside 2 to 4 is skipped. Without a copy, undo writes the Windows defaults of the file. If any step of undo fails, the copy stays; 2.9 also behaves so, because the error stops it first.

- [x] Test `every_tweak_goes_and_comes_back`: for each of the 32 active tweaks without `special` (42 active, 10 with it), on a `FakeSystem` where half of its values exist with other values: apply gives `check == Some(true)`, and undo leaves the fake identical to the start and no copy.
- [x] Test `undo_without_a_copy`: `default` is written when the file has one, and the value is deleted when it is `null`.
- [x] Test `stops_halfway`: with `fail_on` a service, `apply` fails; the copy has the original values; after clearing `fail_on`, `apply` and `undo` leave the start state.
- [x] Test `ignores_what_is_not_its_own`: a copy with an extra `HKLM:\SOFTWARE\Evil` value and an extra service changes neither, and logs two warnings.
- [x] Test `undo_only`: an entry that only an old version wrote is undone when the copy has it, and `apply` never writes it.
- [x] Test `retired`: applied is `true` only while there is a copy, and `apply` fails with `Retirado, no se aplica`.
- [x] Test `other_account`: with `other_account`, a per-user tweak gives `None` in `check`, and `apply` and `undo` fail without touching anything.
- [x] Test `changes_text`: for `priv-telemetry` on an empty PC, the first change is `HKLM\Policies\Windows\DataCollection\AllowTelemetry`, `(no existe)`, `0 (DWord)`.
- [x] Run: fails. Write it. Run: passes. Commit `The engine: check, apply and undo`.

### Task 5: history

Replaces `Add-History`, `Get-History`, `Invoke-Tweaks`.

**Interfaces, produces:** `pub struct Entry { time, source, action, id, text, ok, error: Option<String>, changes: Vec<Change> }` (lower case names in JSON, as now), `History::open(main: &Path, others: &[PathBuf])`, `add(&Entry)`, `all() -> Vec<Entry>`; and in `engine.rs`:

```rust
pub enum Mode { Apply, Undo }
pub struct Outcome { pub id: String, pub result: Result<Done>, pub reboot: bool }
pub enum Done { Changed, AlreadyThere, CannotUndo }
pub fn run(engine: &mut Engine, history: &History, tweaks: &[&Tweak], mode: Mode, step: &mut dyn FnMut(usize, &Tweak)) -> Vec<Outcome>
```

- [x] Test `line_like_29`: an applied tweak adds one line with the keys `time, source, action, id, text, ok, changes` in that order, `source` `tweak` and `action` `apply`; undo writes `revert`.
- [x] Test `one_failure_does_not_stop_the_rest`: three tweaks, the second fails: outcomes ok, error, ok, and the second line has `ok: false` and `error`.
- [x] Test `reads_bad_lines`: a file with a half line gives the other entries.
- [x] Test `cannot_write_history`: a read-only file does not stop the tweak.
- [x] Run: fails. Write it. Run: passes. Commit `History and running several tweaks`.

### Task 6: the protected folder

Replaces `Test-TrustedItem`, `Test-Gone`, `Protect-Folder`, `Test-OwnItem`, `Get-SecureMark`, `Set-SecureMark`, `Confirm-SecureFolder`, `Move-OldSecure`, `Protect-Data`. The rules in `SECURITY.md` do not change.

**Interfaces, produces:** `pub fn open_secure(sys: &mut dyn System, root: &Path) -> Result<SecureFolder>` with `path`, `set_aside: Option<PathBuf>` and `note: Option<String>`; `pub fn is_trusted(path: &Path) -> bool`.

- [x] Port the cases of `tests/Security.Tests.ps1` that use a temporary folder, with the same names. Those that need an administrator are for runners only.
- [x] Test on this PC, without administrator: `is_trusted` is false for a file of the user, for a junction and for a missing file.
- [x] Write it with `GetNamedSecurityInfoW` and `CreateDirectoryW` with a security descriptor, so that the folder is born protected. `Store::open` takes a `&SecureFolder` when it runs as administrator.
- [x] Commit `The protected folder`.

### Task 7: power and devices

Replaces `Get-PowerAc`, `Set-PowerAc`, `Restore-PowerAc`, `Sync-PowerTweaks`, `New-PowerCustom`, `New-DynRegCustom`, `Get-NicKeys`, `Get-GpuMsiKeys` and the scripts `lat-cores`, `lat-pcie`, `lat-usb`, `lat-nagle`, `lat-msi`, `perf-ultimate`, `perf-powermode`, `perf-hibernate`, `lat-memcomp`.

**Interfaces, produces:** `pub fn special(file: &str) -> Option<Box<dyn Special>>` in `special/mod.rs`, by the name of the script. `Custom` keeps its keys: `Prev`, `Scheme`, `Created`, `States`. `System` gains `power_ac`, `set_power_ac`, `active_plan`, `set_active_plan`, `copy_plan`, `delete_plan`, `plan_exists` (the `Power*` functions of `powrprof.dll`), `keys(path) -> Vec<String>` and `gpu_ids() -> Vec<String>`; `FakeSystem` gains the same.

- [x] Tests on the fake: apply and undo of each; undo after the active plan changed restores both plans; `perf-ultimate` applied twice makes one plan, and undo deletes it; its undo falls back to `381b4222-f694-41f0-9685-ff5bb260df2e` when the old plan is gone; a network card that appears after applying is added to `States` before it is written.
- [x] Runner only: `perf-ultimate` and `lat-nagle`, apply and undo.
- [x] Commit `Power plans and per-device tweaks`.

### Task 8: apps and the rest

Replaces the scripts `app-capabilities`, `app-debloat`, `app-edge`, `app-onedrive`, `app-phonelink`, `app-xbox`, `ui-context`, `game-windowed`, and `Get-DebloatPresent`, `Remove-AppList`, `Set-XboxPopupFix`, `Undo-XboxPopupFix`, `Get-OneDriveBlock`, `Get-DxOption`, `Set-DxOption`, `Get-EdgeSetup`.

`System` gains `packages() -> Vec<String>` and `remove_package(name)` (`PackageManager`), `capabilities` and `remove_capability` (the DISM API), and `delete_key(path)`.

- [x] Tests on the fake: port the `Describe 'Xbox: no "ms-gamingoverlay" pop-up...'` block of `tests/Engine.Tests.ps1` with the same names; `app-onedrive` refuses in every case where `Get-OneDriveBlock` does; `game-windowed` changes its own option and keeps the others of the same value.
- [x] Test `all_specials_exist`: every `special` of the catalogue gives `Some`.
- [x] Runner only: `ui-context` and `game-windowed`, apply and undo.
- [x] Commit `Apps, Edge, OneDrive and the remaining tweaks`.

### Task 9: the same as 2.9, proved

- [x] `rs/core/examples/engine.rs`: `check`, `apply <id>`, `undo <id>` with `--backup <file>`, printing JSON. It refuses to run without `GITHUB_ACTIONS=true`.
- [x] `tests/Parity.Tests.ps1`, skipped without `GITHUB_ACTIONS`: for each active tweak that can be undone, on the runner: state A; apply with 2.9; state B and its copy; undo with Rust; the state is A. Then the other way round: apply with Rust, compare with B, undo with 2.9, compare with A. `check` of both engines gives the same for all 63.
- [x] A workflow of its own, `.github/workflows/rust.yml`: format, clippy, `cargo test -- --include-ignored`, and the parity test.
- [x] Ask the owner for the push. Pushed on 2026-12-28. The second run on GitHub passed: all the tests of `core`, and 38 of the 39 tweaks
  go both ways between the two engines. The other one is `perf-hibernate`: a virtual machine cannot turn hibernation back on, with either.
- [x] Commit `Compare the new engine with 2.9 on GitHub`.

## After this plan

Step 3 of the design (window, administrator program, dialogs, Optimize) gets its own plan. It needs Tasks 1 to 7 and the owner's choice of window library.

The administrator program of that plan must also bring over, from 2.9:

- `Move-OldSecure`: the undo copies of 2.3 and older. Without it, people who come from there lose their undo.
- `Protect-Data`: the folder of the preferences and the history.
- `RealSystem::person`: the SID of who uses the PC, when the program runs with another administrator account.
- The line of `app-xbox-popup` in the list of changes of `app-xbox`, which applies and undoes it.
