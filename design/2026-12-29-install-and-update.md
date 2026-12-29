# OptiEleven 3.0: installing, updating and the administrator permission

Design and plan of step 8 of [the design of 3.0](2026-12-28-optieleven-3.md). The owner said yes to it on 2026-12-29.

## What the person sees

- **New PC.** One double click on `OptiEleven-Setup.exe`. A window of ours says that it is installing, Windows asks once, and OptiEleven opens.
- **From 2.9.** Nothing to do. 2.9 finds 3.0, changes itself as in every update, and 3.0 opens. If 3.0 does not open, 2.9 comes back by itself.
- **From 3.0 on.** The window opens at once, always. A new version is downloaded behind and goes in when the window closes, or before with "Restart".
- **Permission.** Windows asks when installing. After that it does not ask again, unless the person wants it to (Settings).
- **Taking it out.** Settings > Apps, as any program. The changes made to Windows stay, and so do their undo copies.

## Where things are

The same places as 2.9, because its updater puts 3.0 there: `Program Files\OptiEleven\app`, with `app.next` (waiting), `app.prev` (the version before, until the new one has opened) and `app.failed`. The marks `.update-trial` and `.update-skip`, `files.txt`, `version.txt`, `update.json` and the names of the programs do not change either.

Only administrators write in `Program Files\OptiEleven`. Nothing that runs as administrator comes from a folder of the person: the installer carries the release inside, and updates are downloaded by the administrator program.

## Who does what

| Program | Role |
|---|---|
| `OptiEleven-Setup.exe` | Carries the zip of its release. Unpacks it in a temporary folder and opens its `OptiEleven.exe --setup`, which is the window of the installer. With `--elevated` it unpacks its own zip again, in Program Files, and puts it in place. With `-Quiet` there is no window. With `-Uninstall` it takes OptiEleven out |
| `OptiEleven-Admin.exe <pipe>` | As until now, and three requests more: download the new version, open again with it, and ask every time or not |
| `OptiEleven-Admin.exe -FromTask <pipe>` | The same, started by the task |
| `OptiEleven-Admin.exe`, a copy outside the app folder | Changes the folders when the window has closed |
| `OptiEleven-Admin.exe --first` | The first start after the updater of 2.9 |
| `OptiEleven-Admin.exe --remove` | The part of taking it out that needs an administrator |
| `OptiEleven-Tray.exe --remove`, a copy in the temporary folder | The part of the person: shortcuts, preferences and the entry of Settings > Apps |
| `OptiEleven.exe --check` | Opens its window where nobody sees it and says if it could |
| `OptiEleven.ps1` | Only opens `OptiEleven.exe`. The updater of 2.9 does not accept a release without it |

The rules are in `core::install`. The programs only call them.

## The task

It is the one of 2.9: `\OptiEleven\Panel <SID>`, which starts `OptiEleven-Admin.exe -FromTask $(Arg0)`. So who comes from 2.9 has it already, and going back to 2.9 finds it as it was. `Arg0` is the name of the pipe. The administrator program checks, as always, that the other end is the `OptiEleven.exe` beside it.

There is no task for a copy outside Program Files, for who has User Account Control at "Always notify", or for who turned it off in Settings (`HKLM\SOFTWARE\OptiEleven`, value `Ask <SID>`, as in 2.9). If the task does not answer in a few seconds, Windows asks.

**What this means.** Any program that runs as the person can also make OptiEleven's window do things, and with the task Windows does not ask. That is why the requests are a closed list, and none takes a command, a path or a value of the registry. `SECURITY.md` says it.

## Updating

1. The window opens. Behind, once a day or with "Check now", it asks GitHub for the newest version (the redirect of `releases/latest`).
2. If there is one and this copy can open the administrator program without a question, it asks it to download it. If Windows would ask, a notice says that there is a new version, and nothing happens until the person presses it.
3. The administrator program downloads the zip and `SHA256SUMS.txt` of that version from GitHub, checks the hash, the version, the signatures and the paths, and leaves it in a folder beside the app.
4. It tries it there: the new `OptiEleven.exe --check` has a minute to open its window, hidden and without administrator rights. If it cannot, that version is deleted, its number goes to `.update-skip`, and it is not tried again. If it can, the folder gets the name `app.next`, so what waits was always tried. This goes on if the window closes in the middle.
5. When the window closes, a copy of `OptiEleven-Admin.exe` closes the icon, changes the folders and opens the icon again. With "Restart", also the window.

Who turns the updates off gets none by itself, not even one that was already waiting. "Check now" and the button of the notice still work.

A copy in a folder of the person downloads the installer of the new version instead, checks it and opens it.

Signatures: a signed copy only takes a release with all its programs signed by the same signer, or by one of the list that is inside the program. A copy without signature takes one without signature, as in 2.9.

## Coming from 2.9

The helper of 2.9 changes the folders, starts `OptiEleven.exe -Page home` as administrator, and brings 2.9 back if that program ends while `.update-trial` is there. So 3.0, when it starts as administrator with that mark, does not open a window: it runs `OptiEleven-Admin.exe --first`, which does the hidden check without administrator rights, takes away the mark and the copy of 2.9, puts the task right and opens the window. The window puts the entry of Settings > Apps and the shortcuts right. If the check fails, it ends with the mark there, and 2.9 comes back.

## Decisions

- The update goes in when the window closes, not before it opens as in 2.9: 3.0 opens in 0.2 seconds and an update is some 25 MB. Cost if wrong: who never closes the window gets it later.
- One installer window, made with the window of the app, instead of another one made apart. Cost: the installer unpacks its files twice.
- The languages of WinUI that OptiEleven does not have are left out of the package.
- A new version is tried before it goes in, not after as in 2.9: the person never sees one that does not open.
- The entry of Settings > Apps and the shortcuts are of the person, so the window writes them, without administrator rights.
- If the task does not answer while OptiEleven looks for a new version by itself, it does not ask Windows: nobody asked for anything.
- The small program that takes OptiEleven out stays in the temporary folder, because a program cannot delete itself.
- The C library goes inside the programs (`crt-static`), only in the package: a clean Windows does not have `VCRUNTIME140.dll`.
- `irm optieleven.app | iex` downloads the installer, checks it and opens it, instead of doing the same work by its own.

## Not tried yet

- An account with User Account Control on: the machines of GitHub have it off, so there Windows never asks. The question, the task without a question and "Always notify" were only tried in parts.
- A real release on GitHub: the tests read the new versions from a folder. The package of a release has no code for that.
- SignPath: `.signpath/app3-configuration.xml` has to be put in the project of SignPath as `app3` before the first tag `v3`.

## Plan

Each task ends with the checks of `rs` in green. What moves folders, makes tasks or installs runs only on GitHub, never on the PC of the owner.

1. **Rules without Windows** (`core/src/install/mod.rs`, `version.rs`, `release.rs`). `Version::parse("v3.0.1")`, `newer`, the tag of the redirect, the hash in `SHA256SUMS.txt`, `Paths::of(app)`, the daily check in `update.json`. Tests: the same cases as `tests/Update.Tests.ps1`.
2. **Folders** (`install/folders.rs`, `unpack.rs`). `unpack(zip, to)` refuses paths outside and more than 1 GB; `extras`, `swap`, `roll_back`, `confirm`, `remove_own`, `leftovers`. Tests with made-up folders, on GitHub.
3. **Windows** (`install/task.rs`, `place.rs`). The task, the protected folder, the entry of Settings > Apps, Win+R, the Start menu. Tests on GitHub.
4. **Programs.** `rs/setup`, the new ways to start `OptiEleven-Admin.exe`, `launch()` by the task, `OptiEleven.exe` with `-Page`, `-Uninstall` and `--setup`.
5. **Window.** The installer and uninstaller, the notice of a new version, and in Settings "Update by itself", "Check now" and "Ask for permission every time".
6. **Package.** `build/Build3.ps1`: programs, libraries of the window, `OptiEleven.ps1`, PresentMon and its license, the installer for another PC, `files.txt`, `version.txt`, zip, installer and `SHA256SUMS.txt`.
7. **The whole way, on GitHub** (`tests/Install3.Tests.ps1`): install, install again, 3.0 to 3.0.1, a 3.0.1 that does not open, 2.9.0 to 3.0, a 3.0 that does not open from 2.9.0, change with 2.9.0 and undo with 3.0, take it out.

## What could go wrong, and its test

- The new version does not open: the old one comes back, from 2.9 and from 3.0.
- A file of the app is in use: nothing changes, and it is tried another day.
- A folder that is not ours has the name `app.next` or `app.prev`: it is not touched.
- A PC without `VCRUNTIME140.dll`: the package is checked not to need it.
- The person says no to Windows: nothing changes, and the installer says it.
