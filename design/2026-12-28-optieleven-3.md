# OptiEleven 3.0: design

Status: approved by the owner on 2026-12-28. Step 1 is done: the owner saw the numbers and chose WinUI (`windows-reactor`).

This file is outside `docs/` because GitHub Pages publishes that folder.

## Why

The owner likes what OptiEleven does, but it does not feel like a finished product. In their words:

- When changes are applied, the app seems to break for a moment and then comes back.
- Questions appear in grey Windows boxes instead of the app's own interface.
- It should be as fast and light as possible.
- The game check is mostly text, with no cover.
- Checking a file sends you to the browser.
- Optimization is spread over too many pages.
- Check my PC only says basic things.

They want one big change that people notice.

## What we found in 2.9.0

- The panel uses more than 30 `MessageBox` calls, 12 of them in `OptiEleven.ps1`.
- While it applies, `Set-Busy` turns off every page and switch and shows an overlay over the whole window. Then `Update-Status` checks all the tweaks again and redraws the page. This is the most likely cause of the "break". It comes from reading the code and has not been reproduced.
- Check a file only opens the VirusTotal page.
- Can my PC run it? compares memory, disk, Windows, 64 bits and video memory. It does not compare the graphics card or the processor by model.

## Decided by the owner (2026-12-28)

1. One new 3.0 written in Rust, built beside the current app. 2.9 stays public and only gets fixes.
2. VirusTotal results inside the app, through our server and our account, once VirusTotal allows it. Until then, each user can add a key of their own.
3. The AI is free for the user, has a limit and costs the owner nothing. If the free amount runs out, the check still works without the AI's explanation. A Claude key of the user keeps working.
4. The AI writes a report and answers questions. Each point has a Fix button. Nothing changes until the user presses it.
5. Look: Windows 11, with more care. Large pictures, less text, our own dialogs and soft animations. Same logo and teal.
6. Games: a large cover and a plain answer, such as "runs well on High; the graphics card is what holds it back". It is always called an estimate. No invented FPS.
7. Two places: **Optimize**, one page with tabs (Recommended, Performance, Latency, Startup, Privacy), and **Games**, where each game has its check, its FPS, its session and its settings.
8. Finished means everything in 2.9 plus everything here (see "Finished").

## Not in 3.0

- Uploading files to VirusTotal. Only the SHA-256 is sent.
- An AI that applies changes, runs commands or opens files.
- An AI model downloaded to the PC.
- Estimated FPS.
- Telemetry, accounts or ads.

It fails, even if it works, if it looks like a web page instead of Windows, if someone loses a tool or an undo copy by updating, or if the owner gets a bill.

## Programs

| Program | Rights | What it does |
|---|---|---|
| `OptiEleven.exe` | User | The window |
| `OptiEleven-Admin.exe` | Administrator | Does the changes. Started by the task in Task Scheduler, as today |
| `OptiEleven-Tray.exe` | User | The icon next to the clock and its window |
| `OptiEleven-Setup.exe` | Administrator | The installer |

The window no longer runs as administrator. It sends the administrator program an action from a fixed list, over a named pipe that only that user can open. The administrator program checks every action again and accepts no paths, commands or registry values from outside, except the ones an action needs (for example, the folder of a program to uninstall), which it validates itself. The rules in `SECURITY.md` about folders, environment variables and modules stay.

The Windows permission prompt cannot be replaced by our own. It still appears once, when installing.

## Code

One Cargo workspace:

- `core`: tweak engine, undo copies, history, cleanup, uninstaller, network, PC facts, game requirements. No window code. Fully tested.
- `app`, `admin`, `tray`, `setup`: the programs above.
- `server`: the small service for VirusTotal and the AI.

The 63 `.tweak.json` files, `lang/*.json` and the format of the undo copies stay. The 17 `.tweak.ps1` files are written again in Rust. No PowerShell runs in 3.0, except where Windows offers no other way. Each such case is listed in `docs/architecture.md`.

### The window library: a trial decides

| Option | For | Against |
|---|---|---|
| `windows-reactor` (Microsoft, real WinUI 3 controls) | Looks and behaves like Windows 11. Narrator, contrast themes and right-to-left come with it | It is a preview and its API may change. It needs the Windows App Runtime |
| Slint (draws its own controls) | Small, with nothing extra to install | We have to imitate Windows 11. Its free licence asks for a visible credit |

First step of the build: the same page (Optimize) in both, measured on a GitHub runner and on the owner's PC with memory (private working set, all processes), time to the first frame and size of the download. The trial also checks Arabic and Narrator. `windows-reactor` wins unless its numbers are worse than 2.9 or something above does not work. The owner sees the numbers.

Results on the owner's PC (2026-12-28, Windows 11 build 26300, 12 logical processors, release builds, five starts each, 42 rows on the page):

| | WinUI (`windows-reactor` 0.101.0) | Slint 1.19.1, drawn by the processor | Slint 1.19.1, drawn by the graphics card |
|---|---|---|---|
| Memory at rest (private working set) | 56 to 57 MB | 12 MB | 61 to 88 MB |
| Graphics memory | 65 MB | 0 | 57 MB |
| Start until the page is drawn | 0.53 to 0.82 s | 0.17 to 0.20 s | 0.63 to 1.85 s |
| Answer while a 7 s change runs | 14 ms | 1 ms | not measured |
| Download | 23 MB zip, 61 MB on disk, with the Windows App Runtime inside | 6 MB zip, one 13 MB program | the same program |
| Arabic | The whole window turns with one call, after a small patch of the library | Letters are right, but the window does not turn: every page needs a second layout | the same |
| Narrator | All 42 switches are there with a name | Only the 11 on screen are there, with a name | not measured |

The table joins the WinUI program with and without the runtime inside: their memory was the same, and only the slowest starts differ.

By the rule above, `windows-reactor` wins: Arabic and Narrator work. Two notes:

- 2.9.0 could not be measured on this PC. It was measured later on GitHub, in the next section, and the choice stands.
- Slint uses about a fifth of the memory and opens about three times faster. The owner saw this table on 2026-12-28 and chose WinUI.

The first patch for right-to-left is in `optieleven-3-trial/right-to-left.patch`. The one in use is `rs/reactor`, and its `OPTIELEVEN.md` says what it adds. The place for the way to measure the trial is `optieleven-3-trial/measure.ps1`. The patch should be offered to Microsoft, so that we do not carry it for long.

### The window of step 3 against 2.9.0

Both on the same GitHub runner on 2026-12-28 (run 52385223969), five times each, with `rs/measure.ps1`. The number is the one in the middle.

| | 3.0, step 3 | 2.9.0 |
|---|---|---|
| Time until there is a window | 0.21 s | 3.25 s |
| Private memory at rest, all its processes | 43 MB | 172 MB |

- 3.0 only has Optimize, History and Settings so far. The numbers have to be taken again when it does everything that 2.9 does.
- The administrator program is not in the 43 MB: it starts with the first change. The icon next to the clock of 2.9 (5 MB) is in the 172.
- On the owner's PC, with the made-up system, the same window uses 62 MB, or 67 MB after opening every tab, and 77 to 92 MB of graphics memory. It opens in 0.2 s, and the first time in 0.57 s.

### With all the tools, against 2.9.0

The same way, on 2026-12-29 (run 52508112679), with the first page and the icon next to the clock in both.

| | 3.0 | 2.9.0 |
|---|---|---|
| Time until there is a window | 0.20 s | 2.64 s |
| Private memory at rest, all its processes | 47 MB | 172 MB |
| Of that, the icon | 3 MB | 5 MB |

## How changes are applied

- A switch applies its own change at once, like in Windows Settings. Only that row shows that it is working. The rest of the window stays usable.
- After a change, only the state of that tweak is read again.
- When it ends, a small notice says so, with **Undo**.
- A restore point is made before the first change of the day, in the background. If it fails, the app asks before going on.
- Our own dialog asks only when something cannot be undone, when several changes go together, or when a restart is needed.
- If a change fails, the switch goes back and the row says why.

## Games

- **My games**: a grid of covers. Games found on the PC use the pictures that Steam already keeps on the disk. A picture is downloaded only if it is missing and the user has allowed the connection to Steam.
- **Any game**: a search over the Steam store, with the same permission as today.
- **The page of a game**: large picture, answer, what holds it back, and a bar for each part (graphics card, processor, memory, disk) against what the game asks for. The full requirements are folded.
- **The answer** comes from a table of our own that orders graphics cards and processors by class. It gives five answers: does not run, Low, Medium, High, Very high. If a part is not in the table, it says that it does not know that part instead of guessing.
- Games that are not on Steam (Fortnite, Valorant, League of Legends, Minecraft, Roblox) come in a small list of ours, with their official requirements, the link they come from and a drawing of ours instead of the cover.

The table must come from sources whose licence allows it. Benchmark sites usually do not.

## Check a file

One page: drop a file and get an answer from 0 to 100 with one of four words: Safe, Probably safe, Suspicious, Dangerous.

The answer adds up:

1. VirusTotal: how many engines flag it, by SHA-256.
2. Microsoft Defender: a scan of that file.
3. The digital signature, and who signed it.
4. Where it was downloaded from, and whether its name hides what it is.

- Any detection by Defender, or by several VirusTotal engines, means Dangerous, whatever the rest says.
- A file that VirusTotal does not know never gets more than Probably safe.
- Without a connection it uses 2, 3 and 4, and says so.
- A small line names VirusTotal as a source. The first time, the page says that the fingerprint of the file is sent and the file is not.

The number is ours, not VirusTotal's. The texts say that this does not replace an antivirus.

## Check my PC

The clever part is on the PC and always works. The AI explains it.

1. **Read** (no changes): parts, drivers and their dates, temperatures the PC gives, disks and their health, memory speed, screens, startup, crashes and errors of the last 30 days, security state of Windows, network, applied tweaks, running programs.
2. **Relate**: rules that join facts. For example: three restarts, a disk with read errors and slow startup are one problem with one fix, not three notices. "Little free space" and "run the antivirus" are shown only when they matter.
3. **Report**: at risk, can be improved, is fine. Each point says what happens, how we know, and what the fix changes, with its button or its steps.
4. **AI**: puts the points in order for that PC, explains them and answers questions.

The AI can only point to fixes that are already in the report. It has no tools. An answer that names a fix that does not exist is dropped. The text that is sent carries no user name, PC name, folders, serial numbers or IP address, and **See what is sent** shows it exactly. It is sent only after the user agrees.

Built on 2026-12-29 with these differences:

- Only the temperature of the graphics card is read. The one of the processor needs a driver of its own.
- Memory integrity is not a point: turning it on costs FPS, and off is normal in a PC for playing.
- Each question to the AI stands alone, with the report but without the questions before.
- The person can also use their own Claude key, and the one kept by 2.9 keeps working.
- The server is not on the Internet yet, so the answers of the free model have not been seen or compared.

On the GitHub runner (run 52427143461), 3.0 with steps 1 to 6 opens in 0.22 s with 45 MB, and 2.9.0 in 3.29 s with 171 MB.

## Server

A Cloudflare Worker on the free plan, in `server/` of the same repository. The keys are secrets of the Worker and never reach the app.

- `POST /check`: takes the facts of the report and the question, checks their shape and size, adds our instructions and calls the model. It does not take free instructions, so it is no use as a general AI.
- `GET /file/<sha256>`: only a valid SHA-256.
- **Limits**: 2 reports and 10 questions a week for each PC, a limit for each IP address and a daily total for everybody below the free amount.
- **No bill**: the account stays on the free plan, where Cloudflare refuses requests instead of charging.
- **Kept**: counters, with a random number for each installation and a hash of the IP address, deleted after 8 days. Not the reports or the questions.
- If the server is down, the app works without it.

Expected capacity, worked out from Cloudflare's price list of 2026-12-23 and not measured: a report with 6,000 tokens in and 1,500 out costs about 290 neurons with `gpt-oss-120b` and about 150 with `gpt-oss-20b` or `glm-5.3-flash`. The free 10,000 neurons a day are then about 34 or 66 reports a day **for all users together**. The model is chosen by comparing answers on ten made-up PCs.

VirusTotal gives 500 requests a day and 4 a minute for each account, only for uses that are not commercial. If OptiEleven is sold, charges money or belongs to a company, it needs a VirusTotal contract. The letter asking for permission also asks whether results may be kept for some days to save requests.

## Updating from 2.9

- The updater of 2.4 to 2.9 only accepts a release that contains `OptiEleven.ps1` and starts through `OptiEleven.exe`. The 3.0 zip carries a small `OptiEleven.ps1` that only opens the new app. It also keeps the names of the programs and `SHA256SUMS.txt`.
- The way back to the previous version, if the new one does not open, keeps working.
- Undo copies, history, preferences, the list of games and the task are kept. Before release, changes made with 2.9 are undone with 3.0 on a runner.
- Windows 11 22H2 or later, x64, as now. ARM64 is not promised.

## Order of the work

Each step ends with something the owner can see. Nothing is released until the last one.

1. Trial of the two window libraries, with numbers.
2. `core` with the tweak engine and the undo copies, tested against the results of the PowerShell engine.
3. The window, the administrator program, our dialogs and Optimize.
4. Games.
5. Check a file, with the server.
6. Check my PC, with the AI.
7. The rest of the tools, one by one, with a list of what 2.9 does.
8. Icon, installer, update from 2.9, languages, accessibility, website.

State on 2026-12-29: steps 1 to 7 are built. Of step 8, the icon next to the clock is built (`rs/tray`), so is the use from the terminal (`rs/console`), and so are [the installer, the updates, the way from 2.9 and the task](2026-12-29-install-and-update.md). The one-file installer for another PC (`rs/apps`), the accessibility of every page and the website with its one-line command (`site/`) are built too. Missing: what only the owner can do (the letter to VirusTotal, the accounts for the server, SignPath) and the release. The README of 3.0 waits in `site/repo/`. Nothing is released.

## Finished

- Everything in the list of 2.9 works, in Spanish, English, French and Arabic.
- Memory with the window open, memory of the icon and time to open are lower than in 2.9.0, measured the same way on the same machine.
- No grey Windows boxes, except the permission prompt.
- The window answers in less than 100 ms while a change that takes 7 seconds is applied.
- On runners: 2.4 to 2.9 update themselves to 3.0, undo changes made before, and go back if 3.0 does not open.
- The owner sees it and says yes to the release.

## Needs the owner

- A Cloudflare account (free) and a VirusTotal account, made by them.
- The letter to VirusTotal, sent by them.
- A yes before installing Rust on their PC, and before any push, tag or release.

## The look, second mockup (2026-12-28)

The owner asked for more on the visual side. The mockup now shows every section. The owner approved it the same day.

- **Window**: one search box in the title bar finds settings, games, apps and sections. The rest of the frame is the one of Windows 11.
- **Home**: the last game large at the top, then the one notice that matters, then four live rings (processor, graphics card, memory, disk).
- **Check my PC**: a drawing of the PC with its parts. The check lights them one by one, and each part opens its point. A laptop gets a drawing of a laptop.
- **Optimize**: each setting has a small drawing of what changes, and the drawing changes with the switch.
- **Games**: four bars on each cover show the quality the PC can hold. The page of a game takes its colours from the cover.
- **Check a file**: one dot for each antivirus, and one colour for each of the four words.
- **Clean up**: blocks as large as what they take. **Network**: live answer time and the DNS servers compared. **Repair**: starts from what the person sees. **History**: a timeline with Undo.
- **Work in progress**: a list of steps in a corner of the window. The rest can be used meanwhile.
- **Settings**: our teal or the accent colour of Windows.

Rules for building it:

- Motion is only size, opacity and position, which `windows-reactor` offers, and it is off when Windows has animations off.
- Colour never says something alone: there is always a word next to it.
- The covers and drawings are measured with the window. If they take too much memory, they are cut.

## Decided by the builder, open to change

- Changes apply at once, without the Apply button.
- The weekly limits of the AI.
- Privacy moves inside Optimize as a tab, and the other sections stay in the menu.
- One restore point a day instead of a question every time.
- The five answers for games and the four words for files.

## New look (2026-12-29)

The owner asked for real pictures of the games, better drawings in Optimize and a look that is not the one of 2.9.

- Covers: first the file of Steam on the disk, then Steam, then the public list of GOG (`gamesdb.gog.com`), which also knows Fortnite, Valorant or Roblox. That list is public but not an official service: if it stops, the painted cover with the name is shown. Only names and numbers of games are sent, and only with permission. A "yes" given to 2.9 is asked again.
- Drawings: white ones of Solar (480 Design, CC BY 4.0) on squares of colour, one SVG each in `rs/app/assets/icons`. Chosen by the user on 2026-12-29 instead of the ones of Microsoft. Every setting has its own. `memory.svg` is ours.
- Home: the one thing that matters is big and first. The last game shows its wide picture, and the ones before it show their covers.
- Optimize: cards in two columns, and a ring with how many are applied.
- The window with the made-up system uses 63 to 72 MB (it was 62 to 67).
- The pictures of the website still show the earlier look. They are taken again when the owner accepts this one.

## Tools (2026-12-29)

The owner looked at Microsoft PC Manager and chose four things that it has and we did not. The code, the drawings and the texts are ours: PC Manager was only looked at from outside, and nothing of it was taken apart.

A new page, **Tools**, between Repair and History, with three tabs: Shortcuts, Pop-up windows and Default apps. Everything that watches is off until the person turns it on, lives in `OptiEleven-Tray.exe` (no new program, no service, no administrator rights) and keeps its notes only in the folder of the person.

- **Shortcuts** (`core::toolbox`): a grid with tools that Windows already has (cut the screen, calculator, volume of each app, night light, magnifier, live captions, task manager...). A fixed list: nothing that comes from outside is opened. The switch of the floating bar is here too.
- **Pop-up windows** (`core::popups`): the icon hears from Windows when a window appears, and notes the ones that came by themselves: small, that cannot be resized, of a program that the person was not using. The person chooses which ones to block. The next time, that window is asked to close (`WM_CLOSE`), like with its own X. No program is ended, and one that does not close is left alone and the page says so.
  - Never noted or blocked: windows of Windows, ours, the ones of programs with administrator rights, large ones, and any that opens while the person uses that program.
  - The page says that blocking the ones of an antivirus can hide a real warning.
  - At most 30 are remembered. Turning it off deletes them, and what the person chose to block.
- **Default apps** (`core::defaults`): browser, mail, PDF, photos, videos and music, read with the public functions of Windows. If one changes, the icon says it once and the page shows the one of before. Windows does not let any program put it back, and we do not go around that: the button opens the right page of Settings.
- **Floating bar** (`rs/bar`): a small bar at the edge of the screen with the memory in use and buttons to free it, to cut the screen and to open the small window. It can be dragged and remembers where it is. It never takes the keyboard, and it hides with a game or a video on the whole screen. It is drawn without WinUI, so that the icon stays small. Everything that it does is also in the small window, which works with the keyboard and with a screen reader.

The page only looks at the files of the icon while the person is in that tab (`app/src/tools.rs`). Turning any of the three on opens the icon if it is not there, and the page says so when the icon does not open with Windows.

## The small window (2026-12-29)

The owner wants the window of the icon to do everything that Microsoft PC Manager does, or more. PC Manager was only looked at from the outside, as any person sees it: nothing of it was decompiled, and nothing of it was copied. Every function here is ours.

It has a menu at its side with six parts:

- **Home**: processor, graphics and memory, free the memory now or by itself when there is little, check the PC, and how many programs are open.
- **Protect**: quick scan with Microsoft Defender (`MpCmdRun.exe -Scan -ScanType 1`, it can be stopped), check a file, Windows Security, Windows Update, pop-up windows, default apps, internet, and repair Windows.
- **Space**: how full the disk is, clean, large files and forgotten downloads, copies, what fills the disk, and the automatic cleanup of Windows.
- **Apps**: uninstall, update, install, startup programs, and the programs that are open, with the memory that each one uses. *Close* asks the program as its X does. Only if it stays open after four seconds, the button becomes *Force*, and the row says that what was not saved is lost.
- **Shortcuts**: the floating bar and the tools of Windows, now also the folder of the screenshots, the sound recorder, a translator (it opens the one of Bing in the browser) and the Microsoft Store.
- **Play**: the game session and the measure of FPS, which PC Manager does not have.

What needs room opens in the whole window, in its place: `--page clean.large`. If the whole window is open already, the new one tells it where to go through a hidden window (`OptiEleven Places`, only a number of a fixed list) and leaves.

The list of open programs leaves out Windows, OptiEleven and the programs with administrator rights, which Windows does not let us close.

Each window writes only the preferences that it changed, so that one does not undo what the other did.

Left out on purpose: making Edge the default browser, how long each app is used (it would need to watch the person all day), the panel of AI agents, and the reminders about downloads.
