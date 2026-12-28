# OptiEleven architecture

One page for whoever maintains the code. The details are in the comments of each file.

## What runs

| Program | Source | Rights | What it does |
|---|---|---|---|
| `OptiEleven.exe` | `launcher/` (C#, .NET Framework 4.8) | Yours, then administrator | Opens the panel. It hosts Windows PowerShell 5.1 inside its own process and runs `OptiEleven.ps1`. |
| `OptiEleven-Admin.exe` | `launcher/admin.c` (C, no .NET) | Administrator | What the task starts. It opens `OptiEleven.exe` with new environment variables, because .NET obeys some of the user's before `Main` runs. |
| `OptiEleven-Tray.exe` | `launcher/Tray*.cs` | Yours, always | The icon next to the clock and its window. It changes nothing itself: it asks `OptiEleven.exe` for it. |
| `OptiEleven-Setup.exe` | `launcher/Setup.cs`, `build/Setup.ps1` | Administrator | The installer. The zip is inside it. |

The panel is `OptiEleven.ps1` (WPF window and tweak engine) plus one folder for each tool in `OptiEleven/tools/`. Work that takes time runs in background runspaces of the same process, which run the script again with `-PanelJob` or `-StatusData`. The window of the icon runs it with `-QuickBoost`, without a window (`Quick.ps1`).

A tweak is a `*.tweak.json` file: registry values, services and scheduled tasks. A few need code and have a `.tweak.ps1` beside it. The state from before a change is saved in `%ProgramData%\OptiEleven.secure`, which only administrators can write.

## Administrator rights

- **First time:** Windows asks. The installer puts the release in `Program Files\OptiEleven\app`; a copy opened from another folder downloads its release again, checks it and puts that one. Then it registers the task `\OptiEleven\Panel <SID>` for that user (`Admin.ps1`).
- **After that:** `OptiEleven.exe` and the icon start that task, and Windows does not ask again. Any program of the user can start it, so it accepts only a page name or a fixed list of actions (`Admin.Allowed` in `launcher/Admin.cs`).
- **No task** for a copy outside Program Files, with User Account Control at "Always notify", or if the user turned it off. Windows then asks every time.
- **Permission refused:** the panel opens read-only.
- **Another account:** a standard user can type the password of an administrator, and Administrator protection in Windows 11 uses a hidden account. `HKCU`, `%APPDATA%` and `%TEMP%` then belong to that account. `Get-OtherAccount` compares the account of the process with the one signed in to the session. If they differ, the panel says so and leaves alone everything that belongs to one account (`PerUser` in the tweaks). It makes no task.

## Updates

`Update.ps1` looks at the newest GitHub release when the panel opens. It downloads the zip and `SHA256SUMS.txt`, and checks the hash and the signatures. The new version waits in `app.next` and replaces `app` at the next start. The old one stays in `app.prev` until the new window has opened once; if it does not open, the old one comes back.

A signed copy accepts only a release signed by its own signer or by one in `$OESigners`. An unsigned copy relies on HTTPS and on the hash, and both files come from the same release: whoever controls the GitHub account controls the update. Signing is what closes that gap.

## Leaving Windows PowerShell 5.1

Microsoft has announced the [retirement of Windows PowerShell 5.1](https://support.microsoft.com/help/5137172): after Windows 11 26H2 it becomes an optional feature, and later it goes away. .NET Framework 4.8 stays with Windows, so the C# programs keep working. The order, with a release that works after each step:

1. **No new window code in PowerShell.** New windows are C#, like the one of the icon.
2. **The tweak engine in C#**, over the same JSON files and the same undo copies. It is the part with the most tests and the least window code. The PowerShell panel calls it.
3. **The `.tweak.ps1` files and the tools** move to C# one by one.
4. **A panel without administrator rights** plus a small elevated process for each action. This also solves the case of another account: what belongs to one account is changed by the process of that account.
5. **The pages of the window** move to C#. Only then is it worth deciding between WPF and WinUI 3.

## The engine of 3.0 (`rs/`, not in any release yet)

`rs/core` is the tweak engine in Rust. It reads the same `*.tweak.json` files and the same undo copies as 2.9, so each can undo what the other applied. `tests/Parity.Tests.ps1` proves it on a GitHub runner.

- `engine.rs` checks, applies and undoes. It reaches Windows only through the trait `System`: `real.rs` is Windows, `fake.rs` a PC in memory for the tests.
- `store.rs` keeps the undo copies and `secure.rs` the folder where they are.
- `special/` has the tweaks that need code. The rest are only data.
- It starts two programs of Windows, by their full path: `powercfg.exe` for hibernation, and `powershell.exe` to turn memory compression back on, which only undoes a retired tweak. Windows documents no other way.

Tests that change Windows are marked `#[ignore]` and stop unless they run on GitHub.
