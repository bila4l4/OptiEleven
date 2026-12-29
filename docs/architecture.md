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

## The window of 3.0 (`rs/app`) and its administrator program (`rs/admin`)

`OptiEleven.exe` is the window. It runs as the person and reads Windows by itself. The only two things that it changes are of that person and of one game: its graphics card and its full screen. `OptiEleven-Admin.exe` makes all the other changes. Windows asks for permission when it starts, which is the first time that the person changes something.

They talk through a named pipe, one JSON message per line:

- The window makes the pipe, with a new random name each time. Only that person, the administrators and Windows can open it, and never from the network.
- The administrator program checks that the program at the other end is the `OptiEleven.exe` beside it. If not, it ends without a word.
- The window can only send the ids of tweaks that are inside the administrator program, and the bare name of a program (`game.exe`) to give it high priority. A path, a command or a registry value has no place in the messages. The programs of Windows are refused.
- The administrator program loads DLLs only from System32, and takes its environment variables from Windows, not from the program that started it.
- If the window closes in the middle of a change, the change is finished and the administrator program ends.

Inside the window:

- `state.rs` is all that the window knows and decides. It has no drawing and no Windows, so its tests are quick. A message goes in and orders come out.
- `worker.rs` carries out the orders in other threads, so that the window never waits: one for the changes, one for the games of this PC and one for the store of Steam. A slow network never holds a switch. `this_pc.rs` does them on the PC, and `demo.rs` on a PC in memory.
- `view/` draws the state with WinUI 3, through `windows-reactor`. `rs/reactor` is a copy of that library with our additions, listed in its `OPTIELEVEN.md`.

## The games of 3.0 (`rs/core/src/games`)

- `library.rs` finds the games of Steam, Epic and GOG in their own files, and the ones added by hand. `settings.rs` has the three settings of a game.
- `steam.rs` reads the store of Steam, and `requirements.rs` takes the parts out of the text that each studio writes. `known.json` has five games that Steam does not sell.
- `parts.rs` gives points to graphics cards and processors, and `answer.rs` compares them. The answer is a quality, never frames per second: those can only be measured. What cannot be compared is said.
- `rs/app/src/net.rs` only opens the store of Steam and its pictures, only with the permission of the person, without cookies and without following to other places. It sends the name or the number of a game, never the parts of the PC.
- Answers and covers are kept 30 days in `%LOCALAPPDATA%\OptiEleven\data\games`.

## The check of a file of 3.0 (`rs/core/src/files`)

- `read.rs` reads the file once: its SHA-256, its first bytes, and where Windows says it came from. `signature.rs` asks Windows who signed it, also in the catalogs, without going to the Internet. `defender.rs` asks Microsoft Defender for this file only.
- `name.rs` finds the names that hide a program. `links.rs` follows a shortcut to the program it opens.
- `virustotal.rs` reads the answer of VirusTotal, and `answer.rs` turns everything into one number, one word and one reason. The number is ours: it is not one of VirusTotal.
- `rs/app/src/guard.rs` does the checks in other threads, and each one appears when it is ready.
- Only the SHA-256 goes to VirusTotal, never the file, and only with the key of the person. `rs/app/src/key.rs` keeps the key encrypted by Windows for that account. A link is opened in the browser, on the site of VirusTotal.
- `server/` is a Cloudflare Worker that will ask VirusTotal for the people without a key. It is not on the Internet, and the app has no code that uses it, until VirusTotal gives its permission. Of an address it keeps, for eight days at most, a sum that cannot be turned back. Its tests: `node --test server/test/server.test.js`.
- The covers are in rows that only exist while they are on the screen. Each one takes about 1 MB of graphics memory.

`cargo run --features optieleven-app/demo --bin OptiEleven -- --demo`, inside `rs/`, opens the window on the PC in memory: nothing changes in Windows. Add `en`, `fr` or `ar` for another language.

`tests/Window3.Tests.ps1` uses the real window on a GitHub runner, and `rs/measure.ps1` measures it against 2.9.

## The check of the PC of 3.0 (`rs/core/src/check`)

- `read.rs` reads Windows into `Facts`, without administrator and without changing anything. Each group is read in its own thread, and one that takes too long is left out: the report says what could not be read.
- `rules.rs` joins the facts into a few points. It has no access to Windows, so `tests/check.rs` tries it with made-up PCs. Each point says what happens, how it is known, and one of the fixes of the closed list `Fix`.
- `fixes.rs` turns a program that opens with Windows and is gone into a tweak, with its undo copy and its line in History. The administrator program looks again that the program is gone before it changes anything. What is asked to Defender (`real/defender.rs`) has nothing to undo.
- `ai.rs` writes what is sent to the AI and reads what comes back. The AI has no tools. It can only put the points in order inside their level and explain them: a point that is not in the report is dropped.
- `rs/app/src/doctor.rs` reads the PC in another thread, and asks Claude with the key of the person or the server in `server/`. The key is kept as the one of VirusTotal, and the one of 2.9 keeps working.
- Nothing is sent until the person has seen the exact text and has said yes. The state (`check.rs`) keeps that text and sends the same one.
- `rs/core/src/sheet.rs` reads what the PC is made of (the tab "Parts"), only when that tab is opened. It reads the TPM and the power plan without administrator. What Windows does not say is not shown.

## Cleaning and the disk in 3.0 (`rs/core/src/clean`, `rs/core/src/disk`)

- `clean/` has the closed list `Junk`. What is of the person is deleted by the window, and what is of Windows by the administrator program. Every file is opened first and deleted through that handle, so a link put in its place cannot send the deletion somewhere else.
- `disk/` looks at the disk once, and the large files, the ones that are twice and the blocks come from that look. Nothing is deleted from there: it goes to the Recycle Bin. Windows, the programs and AppData cannot be chosen.
- The cache of Delivery Optimization is emptied with `powershell.exe` (`Delete-DeliveryOptimizationCache`). Windows documents no other way.
- A forgotten download is a file of the Downloads folder that came, and was last changed, more than three months ago (`same::forgotten`). It uses the same look at the disk.

## The programs in 3.0 (`rs/core/src/programs`)

- `winget.rs` starts winget from its package folder in Program Files, which only Windows can write. To install, the id must be in `list.rs`. Installers that refuse an administrator are run by the window, without rights.
- `installed.rs` reads the list of programs of Windows, `quiet.rs` works out the command that takes one away without questions, and `run.rs` runs it. The administrator program reads that command from the registry itself, and only runs it when the file is under Program Files or Windows. Any other is run by the window, and Windows asks.
- `left.rs` looks for what a program left. The administrator program does its own search: the window only answers with numbers of that list.
- `limits.rs` says what can never go: the folders of Windows and of the person, the ones of other people, the keys that several programs share, and whatever another installed program uses.
- `copies.rs` moves instead of deleting, in the format of 2.9, so each version can put back what the other took away. Keys are copied with `reg.exe`, as 2.9 does. Before one is put back, its file is read to be sure that it writes only that key.
- The tests that move or delete are in `tests/programs_change.rs`, run only on GitHub and in made-up folders.

## Repairs and the connection in 3.0 (`rs/core/src/repair`, `rs/core/src/network`)

- The repairs are the tools of Windows, started by their full path and without a console: `Dism.exe`, `sfc.exe`, `chkdsk.exe` and `netsh.exe`. The administrator program runs them and tells the window the step and the percentage. It only accepts a repair from a closed list. What SFC found is read in `CBS.log`, because its text is in the language of Windows.
- Starting Windows Update again puts its folders aside, so that Windows makes new ones. The cache of the Store (`wsreset.exe`) and the pictures of the icons belong to the person, so the window does them without rights, and they leave no line in the history.
- Changing the DNS servers changes every adapter by cable or Wi-Fi that has a router, never a VPN. The servers that somebody had written are kept in `dns.json`, in the folder that only an administrator can write, and can be put back. The time of each server is that of a real question for a name.
- While the page is open, the window sends one signal a second to the router and to `1.1.1.1`. The speed test talks to `speed.cloudflare.com`, only when the person starts it, and it can be stopped. Neither sends anything about the PC.
- What failed in the last 30 days comes from the event log of Windows. The text to copy has no folders, nor the name of the PC or of the person.
- The battery comes from `powercfg.exe /batteryreport`, read and deleted.

## The game session and the FPS in 3.0 (`rs/core/src/session`, `rs/core/src/fps`, `rs/core/src/live.rs`)

- A game session has two halves. The window closes the programs of the person and opens them again, without rights: `session/person.rs`, with what it closed in `session.json`, in the folder of the preferences. The administrator program pauses services and sets the power mode, and writes each one in `boost.json`, in the protected folder, before it changes it. The file has the format of 2.9, so a session that 2.9 left on can be ended in 3.0.
- Ending gives back what is written there. A service that the person has disabled since stays as it is. What fails stays in the file, to try it again. The services that stopped because they need a paused one come back too.
- If the person says no to the permission, the programs are closed all the same and the page says what was not done.
- Programs close as with the X of their window. After five seconds, what is still there is ended.
- "Free up memory" asks each program of the person for the memory that it is not using (`EmptyWorkingSet`). The program in front is left alone.
- The FPS come from PresentMon 2.6.1 (Intel, MIT), which ships beside the programs. The administrator program looks at its fingerprint, keeps it open so that nobody can change it, and runs it for ten seconds of waiting and sixty of measuring. It does not touch the game.
- Meanwhile the window looks at what is in front, how much each program works, the memory and the heat of the graphics card. Both halves together make a measure (`fps/mod.rs`). They are kept in `fps.json`, in the folder of the preferences; the first time, the ones of 2.9 are read.
- The administrator program reads the pipe in a thread of its own, so that `Stop` is heard while a measure is being made.

## Installing and updating in 3.0 (`rs/core/src/install`, `rs/setup`)

The design is [install and update](../design/2026-12-29-install-and-update.md).

- The rules are in `core/src/install`: the version and the hash of a release, unpacking, the folders, the task, the shortcuts, taking it out. The programs only call them.
- The folders and marks are the ones of 2.9 (`app`, `app.next`, `app.prev`, `.update-trial`, `.update-skip`), because its updater is what puts 3.0 there.
- The window asks for a new version once a day (`rs/app/src/updates.rs`). The administrator program downloads it, checks it and tries it with `OptiEleven.exe --check` (`rs/admin/src/update.rs`). It goes in when the window closes.
- `rs/apps` is `OptiEleven-Apps.exe`, the installer for another PC. The app copies it and adds the ids of the marked programs at its end (`rs/core/src/programs/carry.rs`). It reads only ids of our list, asks for an administrator once and calls winget for each one. `-Quiet` shows nothing and ends with the number of programs that were not installed.
- `rs/setup` is `OptiEleven-Setup.exe`. Its window is the one of the app (`rs/app/src/setup.rs`), from the zip that it carries.
- `build/Build3.ps1` makes the package. `tests/Install3.Tests.ps1` installs it, updates it, comes from the public 2.9.0 and takes it out, only on a machine of GitHub.

## The first page and the settings in 3.0 (`rs/core/src/meter.rs`, `rs/core/src/profile.rs`)

- `Meter` reads the processor (`GetSystemTimes`), the graphics card (the counters of Windows, summed for each part of the card, and the busiest part counts, like in the Task Manager), the memory and the disk of Windows. A reading takes about 3 ms. The window asks each 1.5 s, each 5 s when another window is in front, and not at all when another page is open.
- The card at the top says one thing only, the first that is so: a game session left on, something at risk in the last check, tweaks that Windows changed back, a disk almost full, recommended tweaks that are off, a PC that was never checked, all good. `State::matter` decides it. A tweak counts as changed back when the last line of its history is an `apply` and Windows says that it is off now.
- The last game is the one with the newest `LastPlayed` in the files of Steam. "Play" opens `steam://rungameid/<number>`: `this_pc::browse` accepts that form with a number and `https://`, nothing else.
- A profile is the file of 2.9 (`{"app":"OptiEleven","version":1,"ajustes":[…]}`). Loading one only offers what is off, shows the list and waits for the person. What cannot be undone, what was retired and what this version does not know are left out.
- The restore point that the person asks for is the request `Point`. It is also the one of the day, so the first change after it does not make another.
- "Show technical details" adds to each tweak its keys, services and tasks (`Tweak::technical`), and to each line of the history what changed.
- Ctrl+K goes to the search from any page.

## The icon next to the clock in 3.0 (`rs/tray`, `rs/core/src/icon.rs`, `rs/core/src/ours.rs`)

`OptiEleven-Tray.exe` is only the icon and its menu, drawn by Windows. The window starts it, and it can open with Windows through the same shortcut as 2.9 (`OptiEleven Boost.lnk`). A click opens `OptiEleven.exe --small`: the same program and the same code as the whole window, with memory, the game session, FPS and cleaning. It ends when it is closed, so nothing big stays in memory.

- **One of each.** A named lock for each window and for the icon, different in each folder. The second one brings the first to the front and leaves. `--demo` does not count.
- **What it does by itself.** Two things, off until the person turns them on in Settings: free up memory when more than 85% is in use twice in a row (once every half hour, never with something in full screen), and Ctrl + Alt + B. It needs no administrator for either. What was chosen in 2.9 counts.
- **How they talk.** The window saves `settings.json` and sends the icon a message, and the icon reads the file again. *Exit OptiEleven* closes the windows as their X does.

## OptiEleven from the terminal in 3.0 (`rs/console`)

`OptiEleven-Console.exe` does without a window what 2.9 did with `-Status`, `-Preset` and `-Config`, and it understands those words too, so a script only has to change the name of the program:

```text
OptiEleven-Console --status                        the state of each tweak, changes nothing
OptiEleven-Console --preset recommended|advanced   turns on what is off (as administrator)
OptiEleven-Console --profile profile.json          the file that Settings saves (as administrator)
```

It uses the same engine, copies and history as the window. It only turns on what can be undone, and says what it left out. Without a restore point it changes nothing. It does not work while the window is open, because both would write the same copies. It answers 0 when all went well, 1 when it could not begin, 2 without a restore point and 3 when a tweak failed.

`OptiEleven.exe --page games` opens the window in that page. The names of 2.9 (`cleanup`, `network`...) go to the place where that is now.
