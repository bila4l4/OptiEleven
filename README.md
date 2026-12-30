<div align="center">

<img src="docs/logo.png" width="96" alt="OptiEleven logo">

# OptiEleven

**A Windows 11 tune-up you can undo.**
Say what you want: a faster PC, more space, something fixed or better games. One button checks your PC and says what can be better, and the tweaks can be undone.

[![License: MIT](https://img.shields.io/badge/license-MIT-0d7a72)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/bila4l4/OptiEleven?color=0d7a72)](https://github.com/bila4l4/OptiEleven/releases/latest)
[![Tests](https://github.com/bila4l4/OptiEleven/actions/workflows/rust.yml/badge.svg?branch=main)](https://github.com/bila4l4/OptiEleven/actions/workflows/rust.yml)
![Windows 11](https://img.shields.io/badge/Windows-11-1a1c1c)
![Rust](https://img.shields.io/badge/Rust-WinUI%203-1a1c1c)

**[Download OptiEleven-Setup.exe](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven-Setup.exe)** and open it. Or paste this in PowerShell:

```powershell
irm optieleven.app | iex
```

Website: **[optieleven.app](https://optieleven.app)** · English · [Español](README.es.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/home-en-dark.webp">
  <img src="docs/screenshots/home-en-light.webp" width="820" alt="The first page of OptiEleven: the recommended settings left, six buttons for what you want to do, and how the processor, graphics card, memory and disk are now">
</picture>

</div>

## Why OptiEleven

- **It can be undone.** The original state is saved before the first change, and **Undo changes** gives it back even months later. 4 of the 42 tweaks remove apps and cannot be undone: they ask first. See [what can't be undone](#what-cant-be-undone).
- **Nothing changes by itself.** The check only looks. You press each fix.
- **It is light.** On the same PC, 3.0 opens in 0.3 seconds and uses 49 MB of memory. Version 2.9 took 3.4 seconds and 170 MB.
- **No telemetry, no account, no ads.** The code is here, and GitHub builds each release from it.

## What it does

| | |
|---|---|
| **Home** | Asks what you want to do, with six big buttons: my PC is slow, I need space, something doesn't work, play better, programs, is this file safe. A slow PC gets a guide of four steps. Below, what matters most now, the processor, graphics card, memory and disk live, and **Free up memory**. |
| **Check and repair** | Looks at the disks, the graphics driver, the speed of the memory, the screen, the antivirus and the crashes of the last 30 days. A drawing marks each part: fine, can be better or at risk. An AI can explain the result and answer questions. Also DISM, SFC, disk check, Windows Update, the Store and the network, DNS in one click, a speed test, and why the PC or a game closed. |
| **Free up space** | Temporary files, update leftovers and caches, with their size first. Also large files, duplicates and what fills the disk. |
| **Optimize** | The Windows tweaks, 42 with the ones for gaming: speed, how Windows looks, privacy and preinstalled apps. **Recommended** has the 20 that are safe for almost every PC, with one button for all. If a Windows update changes one, OptiEleven shows it. |
| **Gaming** | Finds your Steam, Epic and GOG games and says at what quality your PC can run each one. **Before you play** closes what you choose while you play and brings it back after. **Measure FPS** compares two runs and says what holds the game back. |
| **Programs** | Installs 107 programs with winget and updates the ones you have. **Create installer** makes one file that installs yours on another PC. The uninstaller finds what a program left behind and keeps a copy of what you remove. Here too, what opens with Windows and the tools that Windows hides. |
| **Protection** | Checks a file with Microsoft Defender and, with your free key, VirusTotal (about 70 antivirus engines), looks at who signed it, and gives you a number and a word. It can also close the pop-up windows that you block, and tell you when something changes your default apps. |
| **Undo changes** | Each change with its date, and **Undo** for the tweaks. |
| **The icon next to the clock** | A small window with six parts: Home, Protect (quick virus scan), Space, Apps (close the programs that are open), Shortcuts and Play. From here you also turn on the **meter over your games**: FPS, graphics card, processor and memory in a corner of the screen. It is a window of its own that never touches the game, so it is not seen over one in exclusive full screen. |

**Ctrl+K** searches settings, games and problems ("blue screen", "disk full"). OptiEleven speaks English, Spanish, French and Arabic, and has a light and a dark theme.

<table>
<tr>
<td><img src="docs/screenshots/check-en-light.webp" alt="Check and repair: a drawing of the PC with a disk at risk and the steps to follow"></td>
<td><img src="docs/screenshots/games-en-light.webp" alt="Gaming: the covers of the games, each with the quality that the PC can run"></td>
<td><img src="docs/screenshots/tweaks-en-light.webp" alt="Optimize: the recommended settings, each with its switch"></td>
</tr>
</table>

<img src="docs/screenshots/demo-en-dark.webp" width="820" alt="Freeing up memory from the small window, its other parts, and undoing a change">

The pictures are of a made-up PC, with drawn covers.

## Get started

1. Open **[OptiEleven-Setup.exe](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven-Setup.exe)**. If Windows shows a blue window, press **More info** > **Run anyway** ([why](#code-signing-policy)).
2. Say yes to the administrator prompt. OptiEleven goes to `Program Files\OptiEleven` and opens.
3. Say what you want to do, or press **Check and repair**.

It needs Windows 11.

**With the command.** `irm optieleven.app | iex` opens OptiEleven if it is installed. If not, it downloads the installer of the latest release, checks it against `SHA256SUMS.txt` and opens it. [Read the script](run.ps1) first if you like.

**Without installing.** Extract [OptiEleven.zip](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven.zip) and open `OptiEleven.exe`. From that copy, Windows asks for an administrator each time.

**To check a download**, compare `Get-FileHash .\OptiEleven-Setup.exe` with `SHA256SUMS.txt` on the [release page](https://github.com/bila4l4/OptiEleven/releases/latest).

### Coming from 2.9

There is nothing to do. Version 2.9 updates itself to 3.0, and if 3.0 does not open on your PC, 2.9 comes back. 3.0 can undo the changes that 2.9 made, and keeps your measurements and your Claude key.

### Updates

OptiEleven looks for a new version once a day, tries it out of sight and installs it when you close the window. If the new version does not open, you keep the one you have. Turn it off in **Settings** > **Update by itself**.

### One administrator prompt

The window has no administrator rights. A second program, `OptiEleven-Admin.exe`, makes the changes, and it only accepts a closed list of them. Windows asks when you install. After that, a task in Task Scheduler opens that program without asking.

To be asked at every change, turn on **Settings** > **Ask for permission every time**. If your User Account Control is at **Always notify**, OptiEleven respects it and makes no task. [SECURITY.md](SECURITY.md) explains what this means.

### Command line

```text
OptiEleven-Console --status                        the state of each tweak, changes nothing
OptiEleven-Console --preset recommended|advanced   turns on what is off (as administrator)
OptiEleven-Console --profile profile.json          the file that Settings saves (as administrator)
```

The program is in `Program Files\OptiEleven\app`. It asks nothing, leaves out what has no undo, and changes nothing if Windows cannot make a restore point. Close the window first. It answers 0 when all went well, 1 when it could not begin, 2 without a restore point and 3 when a tweak failed.

### Uninstall

First undo, from **Undo changes**, the tweaks that you want back: taking the app out leaves them as they are. Then go to Settings > Apps > Installed apps > OptiEleven > **Uninstall**. Your preferences, keys and measurements go too.

The history and the undo copies stay in `%ProgramData%\OptiEleven` and `%ProgramData%\OptiEleven.secure`, so a new install can still undo. Delete those two folders if you do not want them.

## Is it safe?

OptiEleven changes system settings, so read what each one does first. This is what protects you:

- Windows makes a restore point before the first change of the day. If it cannot, OptiEleven asks you before it goes on.
- The undo copies are in a folder that only administrators can write.
- **Settings** > **Show technical details** shows the registry keys, services and tasks that each tweak changes.
- Apps are removed one by one, and OptiEleven asks before each one that has no way back.

### What can't be undone

- **4 tweaks**: Remove preinstalled apps, Remove Phone Link, Remove Xbox apps and Uninstall OneDrive. They have a **Remove** button instead of a switch. No preset or profile turns them on.
- **What Free up space deletes.** Large files and duplicates go to the Recycle Bin instead.
- **Programs that you install, update or uninstall.** What the uninstaller removes after a program goes to a copy that you can restore.
- **Repairs.** They are the tools of Windows. Your DNS servers can be put back.

### Code signing policy

Releases are built from this repository by [GitHub Actions](.github/workflows/release.yml), and each one has its SHA256. We have applied to [SignPath Foundation](https://signpath.org) for free code signing. Until it is approved, releases are **unsigned**, so Windows SmartScreen may warn. Once approved, they are signed with: *Free code signing provided by SignPath.io, certificate by SignPath Foundation.*

- Committers and reviewers: [bila4l4](https://github.com/bila4l4)
- Approvers: [bila4l4](https://github.com/bila4l4)

### Privacy

OptiEleven has no telemetry. Every service it talks to can see your IP address, as with any connection. These are all of them:

| When | Who | What it receives |
|---|---|---|
| Once a day, or when you press **Check now** | GitHub | Nothing about you or your PC. Turn it off in Settings |
| You allow covers in **Gaming** | The Steam store (Valve) and the games list of GOG | The name or the number of a game, never your hardware |
| You check a file with your VirusTotal key | VirusTotal | The fingerprint of the file (SHA-256), never the file |
| You ask the AI | Our server, or Anthropic with your own Claude key | The text that you have seen before: see below |
| You use **Programs** | winget and the maker of each program | What winget needs to install and update |
| **Network and Internet** is open | Your router, 1.1.1.1 and the DNS servers of the list | A signal, and a question for a name |
| You start the speed test | speed.cloudflare.com | Test data |

A link that you check opens on the website of VirusTotal, in your browser. Microsoft Defender may ask Microsoft's cloud about a file, and some repairs (DISM, the Store) download from Microsoft, as Windows does by itself.

**The AI** receives your question, the version of Windows, the parts of the PC, the names of the programs that open with it and the points that the check found. The app shows you the exact text before the first time. Your name and the name of the PC are changed for `***`. No file is ever sent. The AI has no tools: it cannot run anything, and it cannot add a fix that the check did not find.

- **Free, with our server:** 1 report and 3 questions a week. The server gets a random number of your installation, to count them, and the report is read by an AI from Cloudflare. [What it keeps](server/README.md).
- **With your own Claude key:** no weekly limit. It goes to Anthropic, which charges you and has its own [privacy policy](https://www.anthropic.com/legal/privacy).
- **With the AI you already use:** **Copy for your AI** copies the report, to paste it in ChatGPT, Gemini or Copilot. OptiEleven does not send it anywhere.

Your keys are encrypted by Windows for your user. They only leave the PC in the requests to their own service.

## Common problems

**SmartScreen or my antivirus blocks it.** Releases are not signed yet. Press **More info** > **Run anyway** only if the file comes from github.com/bila4l4/OptiEleven or optieleven.app, and compare its SHA256 if you doubt. Do not turn your antivirus off: open an [antivirus report](../../issues/new?template=antivirus_report.yml) with the name of the detection. The installer for another PC is not signed either.

**A tweak says that it belongs to your account.** You gave the password of another administrator, so OptiEleven cannot change what is only of your account. What is for the whole PC works.

**A game is not in the list.** Riot and Xbox games are not found by themselves. Add them by hand.

**Something else.** Open a [bug report](../../issues/new?template=bug_report.yml) with your version of OptiEleven (it is in **Settings**) and of Windows. Issues are public. Security problems go in a [private report](https://github.com/bila4l4/OptiEleven/security/advisories/new).

## How it compares

Some tools of this kind are bigger and older:

- **[WinUtil](https://github.com/ChrisTitusTech/winutil)**: the most popular, with the widest set of options and a big community.
- **[Win11Debloat](https://github.com/Raphire/Win11Debloat)**: a light script to remove preinstalled apps and telemetry.
- **[Sophia Script](https://github.com/farag2/Sophia-Script-for-Windows)**: a very complete PowerShell module, for people who like to edit a script.
- **[Optimizer](https://github.com/hellzerg/optimizer)**: a C# app with tweaks, cleaning and the hosts file.

OptiEleven is for people who want to check the PC, change it and go back from one window. One person maintains it, so it has had less testing on real PCs than those projects.

## Contributing

Reports, tweaks and translations are welcome. Each tweak is one file: see [CONTRIBUTING.md](CONTRIBUTING.md), and [docs/architecture.md](docs/architecture.md) for how the parts fit. What changed in each version is in the [CHANGELOG](CHANGELOG.md).

To start from a clean ISO, there is an [NTLite guide](docs/ntlite-guide.es.md) in Spanish.

## Credits

Icons: Segoe Fluent Icons (part of Windows), [Phosphor Icons](https://phosphoricons.com) (MIT) and [Simple Icons](https://simpleicons.org) (CC0). FPS are measured with [PresentMon](https://github.com/GameTechDev/PresentMon) (MIT). Brand logos belong to their owners. The full list is in [THIRD-PARTY.md](THIRD-PARTY.md).

Ideas came from [Optimizer](https://github.com/hellzerg/optimizer), [WinUtil](https://github.com/ChrisTitusTech/winutil), [ReviOS](https://revi.cc) and others.

## License

[MIT](LICENSE). OptiEleven is not affiliated with Microsoft, Valve or VirusTotal.
