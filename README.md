<div align="center">

<img src="docs/logo.png" width="96" alt="OptiEleven logo">

# OptiEleven

**Your Windows 11, in one place.**
Clean up, free memory, tune privacy and performance, install apps and repair Windows. See each tweak before you apply it. Almost all of them can be undone.

[![License: MIT](https://img.shields.io/badge/license-MIT-0d7a72)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/bila4l4/OptiEleven?color=0d7a72)](https://github.com/bila4l4/OptiEleven/releases/latest)
[![Build and tests](https://github.com/bila4l4/OptiEleven/actions/workflows/release.yml/badge.svg?branch=main)](https://github.com/bila4l4/OptiEleven/actions/workflows/release.yml)
![Windows 11](https://img.shields.io/badge/Windows-11-1a1c1c)
![PowerShell 5.1](https://img.shields.io/badge/PowerShell-5.1-1a1c1c)

**[Download OptiEleven-Setup.exe](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven-Setup.exe)**, open it and the panel appears. Or paste this in PowerShell:

```powershell
irm optieleven.app | iex
```

There is also a [zip](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven.zip) that needs no install. Website: **[optieleven.app](https://optieleven.app)**

English · [Español](README.es.md)

<img src="docs/demo.gif" width="800" alt="OptiEleven demo: the window next to the clock over the panel. Press Free up memory and the 11 of the logo takes off, then the memory in use goes down from 71 to 54 percent">

</div>

## Why OptiEleven

- **See before you apply.** Every tweak shows the registry values, services and tasks it changes, with the value now and the value after: press *More info* on a tweak with the **Show technical details** switch on (at the bottom of the menu; some messages call it *Expert mode*).
- **Tweaks can be undone.** The original state is saved the first time a tweak is applied, and **History** can undo it even months later. 6 of the 61 tweaks remove apps or Windows components and can't be undone from the panel; they are labelled *No undo*. See [what can't be undone](#what-cant-be-undone).
- **One place for the PC chores.** Free memory, clean up disk space, install apps, fix the network and repair Windows without hunting through Settings.
- **No telemetry of its own.** It's PowerShell + WPF. The scripts sit in plain text next to the exe, so you can read what you run.

## Features

| | |
|---|---|
| **Home** | A 0-100 health score for your PC split into privacy, performance, space and startup. Hover a part to see the detail and click it to fix it. Below, **What do you want to do?** lists what the panel can do in plain words: play better, a lighter Windows, free up space and fix problems. **Free up memory** frees RAM and temp files in one click, without changing any tweak. |
| **Check my PC** | One button looks for viruses (with Windows Defender), junk files, programs that slow down startup, recent crashes and odd files, and shows a plan. Nothing changes until you press **Fix what is marked**. With your own Claude key, an optional AI explains the result and answers questions. |
| **Optimize** | Performance, latency and game tweaks, **Game session** (closes what you don't need while you play and brings it back after), per-game settings (**My games**), **Measure FPS** (a game's FPS before and after a change, and what holds it back), **Can my PC run it?** (a game's requirements next to your PC) and startup apps. |
| **Privacy** | Telemetry, ads and suggestions, Copilot and Recall, activity history, Bing in Start and diagnostic services. |
| **Clean up** | Temp files, update leftovers, caches and crash dumps, with the size of each first; **large and duplicate files**, with the downloads you forgot, which go to the Recycle Bin; a WinDirStat-style **disk space** tree; removal of preinstalled apps; and an **uninstaller** that runs each program's own uninstaller and then finds what it left (folders, registry, services, tasks, shortcuts, firewall rules), with a copy you can restore. |
| **Install** | Over 100 apps through winget with real logos and update-all, or a one-file installer for another PC. |
| **Network** | DNS in one click (Cloudflare, Google, Quad9), latency, a speed test and a lag test that says if the drops are at home or outside. |
| **Repair** | DISM + SFC, disk check, network reset, Windows Update reset, Store reset, icon cache and battery report. **Crashes and restarts** says in plain words why a game closed or the PC restarted. |
| **System** | Your PC's hardware, with a **Gaming check** (screen refresh rate and cable, memory modules and speed, graphics driver date, disk health), Windows Update, interface and service tweaks, **Check a file** (SHA-256, VirusTotal and a Defender scan), backups and profiles. |
| **History** | Every change with its date, what it changed before and after, and undo for tweaks. |
| **Search** | **Ctrl+K** finds any tool, tweak, repair or app to install, by name or by what is wrong ("blue screen", "disk full"). |
| **The icon next to the clock** | A small window with the memory in use inside our logo. Press it and it takes off: **Boost** closes the apps you choose, frees memory and deletes temporary files, and opens the apps again when you want. It also lists what is open so you can close it, can free memory by itself when it is almost full, and has shortcuts to the rest. It starts with Windows if you installed OptiEleven; right-click it > **Exit OptiEleven** closes everything. |

61 tweaks with a risk level and two presets: *Recommended* (safe for almost every PC) and *Advanced*. English, Spanish, French and Arabic (in the language of your Windows), light and dark.

<table>
<tr>
<td><img src="docs/screenshots/privacy.png" alt="Privacy page with a tweak open showing what it changes"></td>
<td><img src="docs/screenshots/cleanup.png" alt="Cleanup page with the space you can free"></td>
<td><img src="docs/screenshots/uninstall.png" alt="Uninstaller with what a program left behind, the safe items ticked"></td>
</tr>
</table>

## How it compares

OptiEleven isn't the first tool of its kind, and some are much bigger and older:

- **[WinUtil](https://github.com/ChrisTitusTech/winutil)**: the most popular, with a large app catalog (winget and Chocolatey), tweaks, fixes and Windows Update settings. Choose it for the widest set of options and a big community.
- **[Win11Debloat](https://github.com/Raphire/Win11Debloat)**: a lightweight script focused on removing preinstalled apps and telemetry. Choose it for a quick, scriptable debloat.
- **[Sophia Script](https://github.com/farag2/Sophia-Script-for-Windows)**: a very complete PowerShell module for fine-tuning Windows, for people comfortable editing a script.
- **[Optimizer](https://github.com/hellzerg/optimizer)**: a C# app with tweaks, cleanup and hosts-file editing.

OptiEleven focuses on something else: seeing the exact change before it happens, a dated history where tweaks can be undone one by one, and everyday tools (memory, disk space, cleanup, repairs) in one native-looking app. It's new and maintained by one person, so it has fewer options and less real-world testing than those projects.

## Get started

1. Open **[OptiEleven-Setup.exe](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven-Setup.exe)**. If Windows shows a blue window (the file isn't signed yet), press **More info** > **Run anyway**. Accept the administrator prompt: OptiEleven is installed in `Program Files\OptiEleven`, with a shortcut in the Start menu, and opens. It is the only time Windows asks: from then on the panel and the icon next to the clock open without the prompt ([how](#one-administrator-prompt)).

   Prefer the command? Right-click the Start button → **Terminal**, paste it and press Enter:

   ```powershell
   irm optieleven.app | iex
   ```

   It downloads the latest release into `%LOCALAPPDATA%\OptiEleven`, checks it against the release's `SHA256SUMS.txt` and opens it. With your permission it moves to `Program Files\OptiEleven`, like the installer. Running it again updates it. [Read the script](run.ps1) first if you like; it's short.

   Prefer not to install? **[Download OptiEleven.zip](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven.zip)**, extract it anywhere and double-click **`OptiEleven.exe`**. It's a small launcher that runs `OptiEleven.ps1` from the same folder. If the exe is blocked, `OptiEleven.cmd` does the same thing.

   To check a file first, compare `Get-FileHash .\OptiEleven-Setup.exe` (or the zip) with `SHA256SUMS.txt` on the [release page](https://github.com/bila4l4/OptiEleven/releases/latest). Run it in the folder of the file; capital or small letters don't matter. It shows the download is the published file; it is not a signature.
2. Start on **Home**: press **Check my PC**, or pick what you want to do.
3. To apply tweaks, flip them, review the change sheet and press **Apply changes**. The panel offers a restore point first. Restart if it asks you to.

Requirements: Windows 11 22H2 or later. PowerShell 5.1 and .NET are already part of Windows. Without administrator rights the panel opens read-only, so you can look around safely first: decline the administrator prompt. `OptiEleven.exe` also opens read-only if you decline; `OptiEleven.cmd` doesn't open.

If Windows asks for the password of another administrator, OptiEleven runs with that account. It says so when it opens, and it doesn't change or show as applied what belongs only to your account, such as some tweaks, your startup apps and your temporary files. What is for the whole PC works as usual.

### One administrator prompt

Windows asks once, the first time. With that permission OptiEleven copies itself to `Program Files\OptiEleven`, where other programs without administrator rights can't change it, and makes a task in Task Scheduler that opens it as administrator. The task only opens that copy, on one of its pages or for a Boost, and only your user can start it.

To be asked every time, turn off **Open without asking every time** in the gear menu. If your User Account Control is at its highest level (**Always notify**), OptiEleven respects it and makes no task. A copy opened from a folder of yours (the zip) stays there and asks as always.

### Command line

See the state of every tweak on your PC without changing anything:

```text
PS> .\OptiEleven.ps1 -Status
Category    Tweak                             Risk     Presets Applied
--------    -----                             ----     ------- -------
Privacy     Minimal telemetry                 Safe     R,A     no
Privacy     No ads or suggestions             Safe     R,A     no
Privacy     No Copilot or Recall              Safe     R,A     no
...
```

Other options:

```powershell
.\OptiEleven.ps1 -Status                         # show the state of every tweak, changes nothing
.\OptiEleven.ps1 -Preset Recomendado -NoGui      # apply a preset without the UI (admin); asks nothing, see below
.\OptiEleven.ps1 -Config profile.json -NoGui     # apply an exported profile (admin)
.\OptiEleven.ps1 -Page cleanup                   # open straight on a page (the id in its tool.json)
```

### Uninstall

Undo the tweaks you want back first (from **History**, or turn them off and apply): removing the app leaves them as they are.

**If you used OptiEleven-Setup.exe or the command:** Settings > Apps > Installed apps > OptiEleven > **Uninstall**. It removes the app, its settings, its shortcuts, its task and the icon next to the clock. The history and the saved original states stay in `%ProgramData%\OptiEleven` and `%ProgramData%\OptiEleven.secure`, so a new install can still undo; delete those two folders if you don't want them.

**If you used the zip:** delete its folder, `%LOCALAPPDATA%\OptiEleven` (preferences), `%ProgramData%\OptiEleven` (history and log) and `%ProgramData%\OptiEleven.secure` (backups, the Uninstaller's copies and the My games list), and the registry key `HKLM\SOFTWARE\OptiEleven`.

OptiEleven adds a shortcut to your user's Start menu the first time it opens. To remove it, search for OptiEleven in Start, right-click > **Open file location** and delete the shortcut. It doesn't come back.

Before deleting:

- Turn off the switches in **My games**: those settings are per game, live in the registry and History can't undo them.
- End any open game session (**Finish and restore**).
- If the icon next to the clock is there, right-click it > **Exit OptiEleven**.
- Deleting `%ProgramData%\OptiEleven.secure` also deletes the saved original states, so undo the tweaks first.

If you used the zip, delete its folder too.

## Is it safe?

OptiEleven changes system settings, so read what each one does before you apply it. The design tries hard to keep you out of trouble:

- Backups of the original state live in `%ProgramData%\OptiEleven.secure`, a folder only administrators can write to. The panel notes that folder in the registry key `HKLM\SOFTWARE\OptiEleven` and only uses a folder it made itself.
- The panel offers to create a system restore point before applying.
- Tweaks that can't be undone from the panel (for example uninstalling Edge or OneDrive) are labelled and listed again in the confirmation.
- Risky tweaks are tagged *Moderate* or *Advanced* and say what they affect.

If something goes wrong, see [Common problems](#common-problems) and [how to report it](#how-to-report-a-problem).

### What can't be undone

- **6 tweaks**, labelled *No undo*: Remove preinstalled apps, Remove old components, Uninstall OneDrive, Remove Phone Link, Uninstall Edge and Remove Xbox apps. *Recommended* includes the first one, and *Advanced* the first four: turn them off in the list first if you don't want them. The confirmation names them again. **`-Preset … -NoGui` shows no list and asks nothing**: it removes them straight away.
- **Files you delete** with Cleanup, **Quick Boost** (temporary files, not the Recycle Bin), **Free up memory** (temp files), **Boost FPS** in Game session (full cleanup, and it empties the Recycle Bin) or *Delete permanently* in Disk space, and the Uninstaller's copies once you delete them.
- **Apps you install or update** with Install apps (**Update all** also updates apps that aren't in its list).
- **Repairs**: they run Windows' own tools (DISM, SFC, network reset...).
- **A program you uninstall**: its leftovers are kept in a copy you can restore (History → **See copies**), but the program has to be installed again.
- **My games** settings are logged in History but undone only with their switches in My games.

### Code signing policy

Releases are built from this repository by [GitHub Actions](.github/workflows/release.yml), and the SHA256 of the installer and the zip is published with each release. We have applied to [SignPath Foundation](https://signpath.org) for free code signing. Until it's approved, releases are **unsigned**, so Windows SmartScreen may warn the first time. Once approved, the installer, the exe, the native DLL and the scripts are signed with: *Free code signing provided by SignPath.io, certificate by SignPath Foundation.*

- Committers and reviewers: [bila4l4](https://github.com/bila4l4)
- Approvers: [bila4l4](https://github.com/bila4l4)

### Privacy

OptiEleven has no telemetry and, apart from the update check, only connects when you ask it to. Automatic updates: each time you open it, OptiEleven contacts GitHub (github.com) to check whether there is a new version. That is one HTTPS request that sends nothing about you or your PC (GitHub can see your IP). If there is a new version, it downloads it from that same GitHub release, checks it against the release's SHA256SUMS.txt and installs it before the window opens (or the next time, if the download is slow), keeping the previous version until the new one opens (in a folder it can't safely update, it only shows a notice with the link). Files you add to the folder are kept; changes to the files that come with OptiEleven are not. Turn it off with the gear button > "Check for updates automatically". Apart from that, the only network connections are the ones you start: downloading or updating OptiEleven, opening Install apps (winget reads what's installed) or installing and updating apps with winget, the Uninstall OneDrive tweak (winget), measuring DNS latency (a ping to your router and to each DNS server), the lag test (pings to your router and to 1.1.1.1), the speed test (speed.cloudflare.com), PresentMon for Measure FPS (downloaded once from github.com after you accept it), the Windows repairs that use the network (DISM, Store reset) and searching the Steam store in "Can my PC run it?" after you allow it there. "Check a file" only opens a VirusTotal page in your browser with the file's hash (or the link you typed) in its address: the file is never uploaded, but a link you search reaches VirusTotal. Its Defender scan may check Microsoft's cloud or send samples to Microsoft, depending on your Windows Security settings. "Can my PC run it?" asks first, remembers your choice (you can change it on that page) and then contacts the Steam store (store.steampowered.com, run by Valve) only when you press Search there: it sends the text you searched and the app id of the game you pick, and Valve can see your IP; your hardware is never sent. Pasting requirements uses no network. OptiEleven is not affiliated with Valve or Steam.

**Check my PC** uses no network of its own. A quick scan or an odd-file scan is done by Windows Defender, which may check Microsoft's cloud. The AI in it is off until you add your own Claude key, and it only sends something when you press **Ask the AI**: your question, your Windows version, the amount of memory and the text of the check (names of programs, odd files and games that crashed). Your user folder, your user name and the name of the PC are replaced with `***`, and no file is ever sent. **See what is sent** shows the exact text first. It goes to Anthropic (api.anthropic.com), which bills your key and has its own [privacy policy](https://www.anthropic.com/legal/privacy). The key is stored encrypted by Windows for your user and never leaves the PC except in that request. The AI has no tools: it can't run commands, open files or apply anything. It can only tick fixes that are already in the plan, and you press the button.

## Common problems

**My antivirus or SmartScreen blocks it.** Releases aren't signed yet (see [Code signing policy](#code-signing-policy)), so SmartScreen may show "Windows protected your PC" the first time you open the installer or the exe. Press **More info** > **Run anyway** only if you downloaded it from github.com/bila4l4/OptiEleven or optieleven.app. To check the file, compare its SHA256 with the release's `SHA256SUMS.txt` (see [Get started](#get-started)). If your antivirus flags it, don't turn your antivirus off: send the file to your antivirus as a false positive (Microsoft Defender: https://www.microsoft.com/wdsi/filesubmission) and open an [antivirus report](../../issues/new?template=antivirus_report.yml) with the detection name and the SHA256. The one-file installer from **Install apps** > **Create installer** is made on your PC and isn't signed either, so Windows may warn when it's opened on the other PC.

**"OptiEleven.ps1 is missing from the folder of OptiEleven.exe".** The exe needs the files next to it. Right-click the zip > **Extract All** and open `OptiEleven.exe` from the extracted folder. If it was already extracted, your antivirus may have moved the file: check its protection history and see the point above.

**Buttons are greyed out ("Needs administrator rights").** The panel opened read-only because the administrator prompt was declined. Close it and open it again, and accept the prompt.

**Where is the log?** In `%ProgramData%\OptiEleven\panel.log` (in `%LOCALAPPDATA%\OptiEleven\data` if you opened it without administrator rights). Paste `%ProgramData%\OptiEleven` in the address bar of File Explorer to open the folder.

### How to report a problem

1. Turn on **Show technical details** at the bottom of the menu.
2. Open **System → Activity** and press **Copy for a report**. It copies the version, your Windows build, whether the panel has administrator rights and the last 50 lines of the log. Your user folder shows as `%USERPROFILE%`.
3. Open a [bug report](../../issues/new?template=bug_report.yml) and paste it. Read it before you send it: issues are public.

If the panel doesn't open, paste the last lines of `panel.log` instead. Security problems go in a [private report](https://github.com/bila4l4/OptiEleven/security/advisories/new), not in a public issue.

## Roadmap

Plans, not promises. See the [CHANGELOG](CHANGELOG.md) for what already shipped.

- Signed releases through SignPath Foundation (applied, waiting for approval).
- A page on the website for each tweak, generated from its `.tweak.json`, explaining what it changes.
- Translations keyed by id, so adding a language is easier.
- More testing on clean Windows 11 installs and virtual machines.
- Install apps and Repair without encoded commands.

Ideas and votes are welcome in [issues](../../issues).

## Clean Windows install (optional)

Want to start from a clean ISO? There's a step-by-step [NTLite guide](docs/ntlite-guide.es.md) (Spanish) for building a lean Windows 11 Pro image that still gets updates, with OptiEleven doing the reversible part afterwards.

## Contributing

Bug reports, new tweaks, new tools and translations are very welcome. Each tool and each tweak is its own file; see [CONTRIBUTING.md](CONTRIBUTING.md). Trying it on a clean Windows and telling us what was confusing helps a lot: [docs/testing.md](docs/testing.md) is a step-by-step checklist, with a Windows Sandbox file.

If OptiEleven helped your PC, a ⭐ helps other people find it.

## Credits

- Icons: Segoe Fluent Icons (part of Windows), [Phosphor Icons](https://phosphoricons.com) (MIT) and [Simple Icons](https://simpleicons.org) (CC0). Brand logos belong to their owners. See [THIRD-PARTY.md](THIRD-PARTY.md).
- Ideas from the community tools that came before it: [Optimizer](https://github.com/hellzerg/optimizer), [WinUtil](https://github.com/ChrisTitusTech/winutil), [ReviOS](https://revi.cc) and others.

## License

[MIT](LICENSE). OptiEleven is not affiliated with Microsoft.
