<div align="center">

<img src="docs/logo.png" width="96" alt="OptiEleven logo">

# OptiEleven

**A Windows 11 tune-up you can undo.**

Say what you want: a faster PC, more space, something fixed or better games. One button checks your PC and says what can be better, and the tweaks can be undone.

<a href="https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven-Setup.exe"><img src="https://img.shields.io/badge/Download_for_Windows_11-0d7a72?style=for-the-badge" height="44" alt="Download for Windows 11"></a>

Or paste this in PowerShell:

```powershell
irm optieleven.app | iex
```

[![License: MIT](https://img.shields.io/badge/license-MIT-0d7a72)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/bila4l4/OptiEleven?color=0d7a72)](https://github.com/bila4l4/OptiEleven/releases/latest)
[![Tests](https://github.com/bila4l4/OptiEleven/actions/workflows/rust.yml/badge.svg?branch=main)](https://github.com/bila4l4/OptiEleven/actions/workflows/rust.yml)
![Windows 11](https://img.shields.io/badge/Windows-11-1a1c1c)
![Rust](https://img.shields.io/badge/Rust-WinUI%203-1a1c1c)

[Features](#what-it-does) · [Install](#get-started) · [Is it safe?](#is-it-safe) · [Privacy](#privacy) · [Problems](#common-problems) · [Contribute](#contributing)

**[optieleven.app](https://optieleven.app)** · English · [Español](README.es.md)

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

<table>
<tr>
<td width="56%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/check-en-dark.webp"><img src="docs/screenshots/check-en-light.webp" alt="Check and repair: how many things are at risk, can be better and are fine, each part of the PC, and a failing disk with the steps to follow"></picture></td>
<td>

### Check your PC

One button looks at the disks, the graphics driver, the speed of the memory, the screen, the antivirus and the crashes of the last 30 days.

Each part has a mark: fine, can be better or at risk. What cannot wait goes first, with the fix beside it. An AI can explain the result and answer questions.

</td>
</tr>
<tr>
<td width="56%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/games-en-dark.webp"><img src="docs/screenshots/games-en-light.webp" alt="Gaming: the covers of the games, each with the quality that the PC can run"></picture></td>
<td>

### Play better

Finds your Steam, Epic and GOG games and says at what quality your PC can run each one.

**Before you play** closes what you choose while you play and brings it back after. **Measure FPS** compares two runs and says what holds the game back.

</td>
</tr>
<tr>
<td width="56%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/tweaks-en-dark.webp"><img src="docs/screenshots/tweaks-en-light.webp" alt="Optimize: the recommended settings, each with its switch"></picture></td>
<td>

### Tune Windows, and go back

42 tweaks with the ones for gaming: speed, how Windows looks, privacy and preinstalled apps. **Recommended** has the 20 that are safe for almost every PC, with one button for all.

If a Windows update changes one, OptiEleven shows it. **Undo changes** has each change with its date.

</td>
</tr>
<tr>
<td width="56%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/file-en-dark.webp"><img src="docs/screenshots/file-en-light.webp" alt="Check a file: a number, a word, and what Microsoft Defender, VirusTotal and the signature say"></picture></td>
<td>

### Know if a file is safe

Asks Microsoft Defender and, with your free key, VirusTotal (about 70 antivirus engines), looks at who signed it, and gives you a number and a word.

</td>
</tr>
</table>

**And also:**

| | |
|---|---|
| **Free up space** | Temporary files, update leftovers and caches, with their size first. Large files, duplicates and what fills the disk. |
| **Repair** | DISM, SFC, disk check, Windows Update, the Store and the network, DNS in one click, a speed test, and why the PC or a game closed. |
| **Programs** | Installs 107 programs with winget and updates the ones you have. **Create installer** makes one file that installs yours on another PC. The uninstaller finds what a program left behind and keeps a copy of what you remove. |
| **Protection** | Closes the pop-up windows that you block, and tells you when something changes your default apps. |
| **The icon next to the clock** | A small window to free up memory, scan for viruses, close programs and play. From here you also turn on the **meter over your games**: FPS, graphics card, processor and memory in a corner. It never touches the game, so it is not seen over one in exclusive full screen. |

**Ctrl+K** searches settings, games and problems ("blue screen", "disk full"). OptiEleven speaks English, Spanish, French and Arabic, and has a light and a dark theme.

<div align="center"><img src="docs/screenshots/demo-en-dark.webp" width="820" alt="Freeing up memory from the small window, its other parts, and undoing a change"></div>

The pictures are of a made-up PC, with drawn covers.

## Get started

1. Open **[OptiEleven-Setup.exe](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven-Setup.exe)**. If Windows shows a blue window, press **More info** > **Run anyway** ([why](#code-signing-policy)).
2. Say yes to the administrator prompt. OptiEleven goes to `Program Files\OptiEleven` and opens.
3. Say what you want to do, or press **Check and repair**.

It needs Windows 11.

**With the command.** `irm optieleven.app | iex` opens OptiEleven if it is installed. If not, it downloads the installer of the latest release, checks it against `SHA256SUMS.txt` and opens it. [Read the script](run.ps1) first if you like.

**Without installing.** Extract [OptiEleven.zip](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven.zip) and open `OptiEleven.exe`. From that copy, Windows asks for an administrator each time.

**To check a download**, compare `Get-FileHash .\OptiEleven-Setup.exe` with `SHA256SUMS.txt` on the [release page](https://github.com/bila4l4/OptiEleven/releases/latest).

Updates, the administrator prompt, the command line and how to uninstall are in the **[manual](docs/manual.md)**.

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

Releases are built from this repository by [GitHub Actions](.github/workflows/release.yml), and each one has its SHA256. Releases are **unsigned** for now, so Windows SmartScreen may warn. Compare the SHA256 of your file with the one of the release.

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

**The AI** receives your question, the version of Windows, the parts of the PC, the names of the programs that open with it and the points that the check found. The first time, the app says what kind of things go out and waits for your yes. The exact text of each report stays on your PC, in **Undo changes**, for you to see after it is sent. Your name and the name of the PC are changed for `***`. No file is ever sent. The AI has no tools: it cannot run anything, and it cannot add a fix that the check did not find.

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

Reports, tweaks and translations are welcome, in English or Spanish. Each tweak is one file: see [CONTRIBUTING.md](CONTRIBUTING.md). For ideas and questions there are [Discussions](https://github.com/bila4l4/OptiEleven/discussions).

To try the window with a made-up PC, which changes nothing in yours, you need [Rust](https://rustup.rs):

```powershell
cargo run --manifest-path rs/Cargo.toml -p optieleven-app --features optieleven-app/demo -- --demo
```

| Folder | What it has |
|---|---|
| [`rs`](rs) | The app, in Rust: the window, the administrator program, the icon, the installer and what they share |
| [`OptiEleven`](OptiEleven) | The tweaks and the languages, one file each, and the app of 2.9 |
| [`server`](server) | The free AI, which runs on Cloudflare |
| [`docs`](docs) | The website, the [manual](docs/manual.md) and [how the parts fit](docs/architecture.md) |
| [`tests`](tests) | The tests of the window, of installing and of updating, which run on GitHub |

What changed in each version is in the [CHANGELOG](CHANGELOG.md).

To start from a clean ISO, there is an [NTLite guide](docs/ntlite-guide.es.md) in Spanish.

## Credits

Icons: [Solar](https://www.figma.com/community/file/1166831539721848736) by 480 Design ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), Segoe Fluent Icons (part of Windows), [Phosphor Icons](https://phosphoricons.com) (MIT) and [Simple Icons](https://simpleicons.org) (CC0). FPS are measured with [PresentMon](https://github.com/GameTechDev/PresentMon) (MIT). Brand logos belong to their owners. The full list is in [THIRD-PARTY.md](THIRD-PARTY.md).

Ideas came from [Optimizer](https://github.com/hellzerg/optimizer), [WinUtil](https://github.com/ChrisTitusTech/winutil), [ReviOS](https://revi.cc) and others.

## License

[MIT](LICENSE). OptiEleven is not affiliated with Microsoft, Valve or VirusTotal.
