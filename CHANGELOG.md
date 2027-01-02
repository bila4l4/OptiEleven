# Changelog

What changed in each release. The full notes and downloads are on the [releases page](https://github.com/bila4l4/OptiEleven/releases).

## 3.2.1 (2027-01-02)

- **A short notice before the AI gets the report.** It says what kind of things are sent, and that your name and your personal data are not.
- **The history keeps what was sent.** Each report for the AI is a line of **Undo changes**, and **See details** shows it word for word. Before, the whole text was in the window that asks.

## 3.2.0 (2027-01-02)

- **A new page for Check my PC.** A ring says at a glance how many things are at risk, can be better and are fine. What cannot wait goes first, and the button that fixes each thing is in its own line.
- **Each part with what it is.** The processor, the memory, the graphics card, the disks, the screen and Windows, with their model and a mark. Press one to see only its points.
- **Asking the AI is a talk now**, with two questions ready to press. What is sent to it is the same as before.

## 3.1.0 (2026-12-30)

- **You see the memory that was freed.** Our logo comes in at the bottom of the desktop, opens and counts how much, and goes in about two seconds. It takes no clicks and never the keyboard, it is not shown over a game, and it stays still when Windows has its animations off.
- **A new small window.** The one of the icon next to the clock begins with the memory: how much is free, and one large button. Below, the processor, the graphics card and the disk in a line, and the rest in lists that go together. The switch of the floating bar is there too.
- **A meter over your games.** Images per second with their line of the last half minute, graphics card, processor and memory, in the corner that you choose. It is turned on from the small window or from Settings. It is a window of its own that never touches the game and takes no clicks, so it is not seen over a game in exclusive full screen: use borderless. The images need the administrator program without questions; without it, the meter shows the rest.
- **A calmer panel.** What each page is for goes first, over our colour. The lists are in one card instead of one box for each thing, the tabs are quieter, and the green is only on the button that matters.
- **Quieter when nothing happens.** The first page is only drawn again when the numbers change enough to see it.
- **Which update fails.** When Windows could not install an update and has not done it since, Check my PC says which one and with what error.
- **Games with anti-cheat.** The parts of the PC say if it has Secure Boot and TPM 2.0, that some games ask for to play online.
- **The history can be copied**, to paste it when you ask for help. The name of your user folder is hidden.
- **Two links in Settings** to give your opinion and to see the project on GitHub. They open in your browser, and nothing asks you for it.

## 3.0.0 (2026-12-30)

OptiEleven is a new program, written in Rust with the window of Windows 11. Version 2.9 updates itself to it, and comes back if 3.0 does not open. 3.0 can undo what 2.9 changed.

- **It opens at once and uses less.** On the same PC, 0.3 seconds instead of 3.4, and 49 MB of memory instead of 170.
- **The window has no administrator rights.** A second program makes the changes, from a closed list. Windows asks when you install and not after that, unless you want it to.
- **It asks what you want to do.** Home has six big buttons in ordinary words, and a slow PC gets a guide of four steps. The menu has seven places with their names, and the search says where each thing is.
- **Check and repair** draws your PC and marks each part: fine, can be better or at risk, with the steps to fix it. The parts are listed too, to copy them.
- **A free AI** puts that report in plain words and answers your questions, without an account or a key: 1 report and 3 questions a week. Nothing is sent until you ask, and you see it word for word before. You can also use your own Claude key, or copy the report for the AI that you already use.
- **Check a file**: Microsoft Defender, who signed it and, with your free key, VirusTotal. It gives a number and a word.
- **Gaming**: your Steam, Epic and GOG games with their covers, and at what quality your PC can run each one. Before you play closes what you choose and brings it back. Measure FPS compares two runs.
- **Free up space**: also large files, duplicates and what fills the disk. Those two only go to the Recycle Bin, and only the ones that you choose.
- **Programs**: installs 107, updates the ones that you have, and its uninstaller finds what a program left behind.
- **Protection** also closes the pop-up windows that you block, and tells you when something changes your default apps.
- **The tools that Windows hides**, together in Programs, and a small floating bar with the memory.
- **The icon next to the clock** opens a small window with six parts: Home, Protect, Space, Apps, Shortcuts and Play.
- **Updates wait for you.** They download behind, are tried out of sight and go in when you close the window.
- **From the terminal**: `OptiEleven-Console` says the state of each tweak and applies a preset or your profile.

## 2.9.0 (2026-12-25)

- **Do it from the icon next to the clock.** Its window now cleans, checks your PC, starts and ends a game session, measures FPS and turns off what opens with Windows, all without opening the panel. The panel is for the rest.
- **Ctrl + Alt + B** opens that window from anywhere, if you turn it on in its preferences.
- **Cleanup leaves recent files alone**: anything from the last 24 hours or in use stays in the temporary folders, and Windows Update's downloads are not touched while an update is unfinished.
- **It opens faster**: what the window doesn't need to be drawn is read once it is on the screen.
- **More at home in Windows 11**: one button in the taskbar from the first moment, with its own tasks on right-click; it follows the theme, the contrast themes, the text size, the animations and the scale of each screen; and it closes at once when Windows shuts down.
- **Fewer tweaks, only the ones that do something**: 42. 21 are retired because they did nothing on today's Windows, or cost more than they gave. If you have one applied, you still see it, with the reason and its Undo.
- **No preset removes apps any more.** What can't be undone is turned on one by one. OneDrive isn't uninstalled while it has files that are only in the cloud, or your Desktop, Documents or Pictures inside.
- **Two new tweaks**: Windows restarts for updates outside your hours, and the Windows optimization for games in a window.
- **"Boost FPS" is now "Get ready to play"**, which is what it does. It asks apps to close before forcing them, and it no longer deletes anything.
- **Check my PC** says whether memory integrity is on. Crash dumps and Windows logs are no longer marked by default in Cleanup.
- **History** keeps every change of a tweak, also when it changes more than one thing.
- **The installer goes straight to Program Files**: one administrator prompt, and nothing is left in your user folder. If you say no, it installs only for you, as before.
- **Safer as administrator.** What opens the panel without the prompt is now a small native program that starts from a clean environment, so another program can't slip a DLL in. The panel doesn't trust a data folder that something else made first, it loads only the PowerShell modules of Windows, and the links and files you open from it run without administrator rights.
- **With the password of another account**, OptiEleven says so and leaves alone what belongs only to your account, instead of changing it in the other one.

## 2.8.0 (2026-12-25)

- **One window.** However many times you click, there is one OptiEleven: the other clicks bring it to the front. While it loads, a small window says so.
- **It opens maximized** the first time, and after that as you left it: size, place and maximized or not.
- **The icon next to the clock is always there** while OptiEleven is running. Its menu, and the gear menu, have **Exit OptiEleven**, which closes the panel and the icon, with nothing left in the background. "Remove this icon" is gone.
- **French and Arabic**, next to English and Spanish. OptiEleven starts in the language of your Windows, and in Arabic everything goes from right to left. The language button still changes it.
- **It updates itself when you open it.** It looks for a new version each time, and if there is one it goes in before the window opens. Turn it off in the gear menu.
- The website opens in English; EN / ES changes it.

## 2.7.0 (2026-12-25)

- **One administrator prompt.** Windows asks once, the first time; after that the panel and the icon next to the clock open without it. For that OptiEleven moves to `Program Files\OptiEleven`, where programs without administrator rights can't change it, and opens through a task of its own in Task Scheduler. An installed copy moves by itself the first time it opens after the update, with its shortcuts. You can turn this off in the gear menu, and it stays off if your User Account Control is at **Always notify**. How it is kept safe is in [SECURITY.md](SECURITY.md).
- **A new window next to the clock**, with a look of its own: our logo shows how much memory is in use, and when you press it the 11 takes off while it frees memory and temporary files. It has new pages: the apps that are open, to close them; the rest of the tools; and its preferences.
- **Boost by itself**, if you turn it on: when memory stays almost full it frees some, at most every 30 minutes and never over a full-screen game. It closes no apps.
- **Large and duplicate files**, a new tool in Clean up: finds what takes the most space in your folders or in a whole drive, the files you have twice (it compares what is inside, not the name) and the downloads nobody has touched in three months. You choose, and everything goes to the Recycle Bin. One copy of each duplicate always stays, and it doesn't look inside Windows, programs or games.
- **New Home.** Everything the panel can do is in sight, in plain words, under **What do you want to do?** The health ring is smaller, with **Check my PC** next to it.
- **The menu opens.** Click a section and its pages appear under it, so you no longer have to guess what is inside.
- The icon next to the clock starts with Windows in an installed copy. Its preferences turn that off, and a notice says so the first time.
- Opening OptiEleven when it is already open brings its window to the front instead of opening another.

## 2.6.0 (2026-12-25)

- **OptiEleven-Setup.exe**, a one-file installer: download it, open it, and the panel appears. It installs for your user, adds the Start menu shortcut, and Settings > Apps > Installed apps can remove it. The PowerShell line and the zip still work, and an installed copy updates itself like the others.
- **Check my PC**, a new page: one button asks Windows Defender about viruses, adds up the junk files and reads the startup programs, the free space, the recent crashes and the odd files in your folders (a program that pretends to be a document, a script in Downloads). It shows a plan with the safe fixes ticked, and nothing changes until you press the button once. Tweaks go to History as always. Odd files are shown, never deleted: Defender decides if they are a virus. Your documents and photos are never part of the plan.
- **Optional AI in Check my PC**, with your own Claude key: it explains the result in plain words, answers questions and ticks the fixes it would do. It has fixed limits: it reads the text of the check, it has no tools, it can't run commands, open files, turn Defender off or apply anything. You can see the exact text before it is sent, without folders, your user name or the name of the PC. Without a key, nothing is sent and the check works the same.
- **The icon next to the clock** now appears when you open OptiEleven and stays when you close the window. Its small window is new: memory and temporary files at a glance, Quick Boost, the apps it will close, and shortcuts to the check, cleanup, FPS and repairs. Right-click it to remove it; it doesn't start with Windows unless you turn that on.
- **New website**: real pictures of the app, the download in one click with what to press if Windows warns, dark mode, and English or Spanish by the language of your browser. It loads nothing from other sites and has a content security policy.

## 2.5.0 (2026-12-24)

- **Measure FPS**, a new tool: records one minute of the game in front and shows its average FPS and its slowest 1%, next to the time before, with the number of tweaks that were on, so you can see whether a change helped on your PC. It also says what holds the game back: the graphics card, the refresh rate of the screen, or the processor (or an FPS limit), and what to do about it, and which other programs were using the processor while you played. It warns when the memory of the graphics card filled up, when almost no RAM was left and when the card got very hot, three usual causes of stutter. It uses [PresentMon](https://github.com/GameTechDev/PresentMon) (Intel, MIT), which reads the frame events of Windows and doesn't touch the game. It is downloaded from GitHub the first time, only if you agree, and its SHA256 is checked every time before it runs.
- **Boost icon next to the clock** (off until you turn it on in the gear menu): click it for **Quick Boost**, a small window that closes the apps you choose, frees memory and deletes temporary files, and shows how much of each it freed. It lists what is open before closing it, and **Finish and restore** opens it again. It asks for administrator permission each time, leaves the recycle bin alone and pauses no services. The icon stays when the panel is closed, can start with Windows if you want (right click), and is removed from its own menu. An update closes it and starts it again.
- **Crashes and restarts**, a new tool in Repair: reads what Windows wrote down in the last 30 days (blue screens, sudden restarts, graphics driver failures, hardware and disk errors, programs that crashed) and says in plain words what it points to. It only reads, works without administrator rights, and can copy a report without paths or names.
- **Speed test** also measures the ping while the connection is busy (bufferbloat) and says whether downloads at home will be felt in online games, and where that is fixed. A stalled connection no longer keeps the test waiting for minutes.
- **My games** marks the games that are on a mechanical hard disk, and each game's "..." menu opens Measure FPS.
- **Lag test** in Network: 20 seconds of pings to your router and to the internet (1.1.1.1) at the same time. It says whether data gets lost, and whether that starts at home (Wi-Fi, cable) or outside (your provider).
- **Home** tells you on its own when a disk is failing, there were blue screens or hardware errors in the last 30 days, a screen or the memory runs below its speed, the Windows disk is almost full, or the screen hangs from the motherboard, and opens the page with the details.
- **Install apps**: **Select the ones I have** picks every app of the list that is already on your PC. With Create installer you get one file that puts them back on another PC or after a clean install. New tabs show only the chosen ones or the ones you have. An app that can't be installed from your account, or that never ends, says why instead of a code. Going back to the page during an install no longer lets a second one start.
- **Home**: when Windows has undone some of your tweaks, Review now marks them, so Apply puts them back (before, you had to find them in the list).
- After an update, the notice has a **What's new** button that opens the notes of that version.
- **Keyboard and screen readers**: the category cards, the path above the title, the administrator chip, the drives and Home's summary were only for the mouse. Now they work with Tab and Enter, and every button and switch says its name. Switches and tabs also react to the toggle action of Narrator and voice control; before they moved and did nothing.
- **Lighter while open**: a loading spinner kept turning after it was gone and used up to a tenth of a processor core for as long as the panel was open. Minimized, the panel now uses none, and it gives its memory back: about 20 MB in use instead of 330.
- **Temperature of the graphics card** in the bar at the bottom, read from its driver, without administrator rights. Before it showed the one of the motherboard, which most PCs don't give ("n/a").
- **Game session** remembers what you mark, for the next time and for the Boost window of the icon next to the clock. It can also close Google Drive, Dropbox, Slack, Telegram, Zoom and Wallpaper Engine (off until you mark them), and the apps you have open come first in the list.
- **Search** (Ctrl+K) also finds the apps to install, the repairs and the backup actions, ignores accents, knows more everyday words ("blue screen", "disk full", "internet", "slow"), and with a whole sentence shows what fits best instead of nothing.
- **Moving around**: clicking the highlighted section of the menu goes back to its first page, and All tweaks stays open after a language change or a restart as administrator, instead of ending in Home.
- **Game session**: the text says when Boost FPS is noticed (a PC short of memory or processor) and points to Measure FPS to check it; its labels are no longer cut in a narrow window.
- **Install line**: if the power went out in the middle of an update and the app was left only under its backup name, running the line again puts it back. When nothing could be installed, it says so and where to download the zip.
- **Gaming check** in My PC: a button that looks for a screen running below the highest refresh rate it offers at its resolution, a single memory module, a gaming memory kit running below the speed it is sold at (XMP or EXPO off), a laptop on battery, a tower with its screen plugged into the motherboard instead of the graphics card, a graphics driver more than 12 months old, a disk that says it is failing and a Windows disk that is almost full, and says how to fix each one. An old driver has a button to the drivers page of your card's maker, and the full disk one to Cleanup. It only reads, and says so when Windows doesn't give a value.
- **In the Start menu and Windows search**: OptiEleven puts its shortcut there, with its icon, the first time it opens, however you installed it (the PowerShell line, the zip or an automatic update). Only for your user, without administrator rights. If you delete it, it doesn't come back.
- **The window no longer freezes while it works**: applying and reverting tweaks, the restore point, the booster, Free up memory, the recycle bin, the DNS change and the Explorer restart ran on the window's own thread. Now they run in the background, with what is being done on screen. In a test with fake tweaks that take 7 seconds, the longest freeze went from 7.2 seconds to 0.2. The panel can't be closed in the middle of a change: it asks you to wait.
- **Repairs open an administrator console**: Repair Windows files, Check the disk, Reset the network, Reset Windows Update and Clean old components ask Windows for permission when the panel doesn't have it (their buttons were off), and the console says whether it runs as administrator. If you say no, the panel says that nothing was done. Repair the Microsoft Store, Rebuild the icon cache and the battery report work on your own account and don't ask.
- **The left side keeps its color**: the menu on the left turned white while the panel worked, glaring in the dark theme, because Windows paints a disabled list white. It now keeps the color of the theme.
- **Remove Xbox apps** also turns off Windows capture (`AppCaptureEnabled`), so Windows doesn't ask for an app to open 'ms-gamingoverlay' when a game starts. It is also a tweak of its own, **Stop the Game Bar pop-up**, for those who removed the apps with an older version; it can be undone and doesn't touch the values of *Background recording off*.

## 2.4.0 (2026-12-22)

- **Safer protected folder**: if `secure\` (backups and booster state) was created or changed by a non-administrator, the panel moves it aside as `secure.untrusted-<date>` and starts a clean one; nothing is deleted. Old backups from the Gaming Panel folder are no longer imported, and the cached native DLL loads only when Administrators or SYSTEM own it.
- **Revert writes only what the tweak declares**: values, services and tasks in a backup that the tweak never touches are skipped and logged.
- A damaged `backup.json` is kept aside as `.corrupt-<date>` instead of being overwritten, and backups are written to a temporary file first.
- **My games**: the list of games added by hand moves to the protected folder (the old file is read once if it is trusted). The game search runs in the background; libraries with accents in the path are found; each game has a "..." menu with Can my PC run it?, Open game folder and Remove. Removing a game also removes its tweaks. High priority is only written for a valid `.exe` name and is turned off when two games share one. Switches have names for screen readers.
- **Install apps**: winget gets its arguments as a list (no `Invoke-Expression`); searching with `[` no longer fails, and it also finds apps by winget Id; "N of M apps" and a "none match" note; a clear message when winget is missing or too old instead of "0 of N"; "Update all" asks first and shows the elapsed minutes; "Clear selection" button; installed apps show "Installed" (no update promise); app cards work with the keyboard and screen readers; "Create installer" no longer freezes the window and says the `.exe` is not signed.
- Ctrl+F jumps to the search box of the open page; Esc clears it.
- "Copy for a report" button in Activity: version, Windows build, admin yes/no and the last 50 log lines, with your user folder hidden.
- The window fits at 200% scale and on small screens (minimum 900x500, less if the screen is smaller); the "working" overlay keeps keyboard focus and Esc cancels it.
- Muted text has better contrast.
- **Automatic updates**: at most once a day the panel asks GitHub whether there is a new version, in the background. A new one is downloaded from its GitHub release, checked against SHA256SUMS.txt (and its signature, once releases are signed), and goes in the next time OptiEleven opens, or at once with **Restart** on the notice. The previous version is kept until the new one opens its window; if it fails to open, OptiEleven goes back to the previous version by itself and doesn't take that version again.
- Works for the install made with `irm optieleven.app | iex` and for a zip copy in a folder of yours. Files of yours inside the folder (an exported profile, a tweak of your own) are kept. A copy in Program Files, in a folder only administrators can change, or mixed with many other files is never updated in place: it shows a notice with the download link.
- **Settings** (gear button, next to the theme): "Check for updates automatically" (on by default) and "Check now". Turned off, OptiEleven doesn't contact GitHub on its own.
- Copies of 2.3.0 and older don't have this yet: run `irm optieleven.app | iex` once (or download the new zip) and from then on updates arrive by themselves.
- **Undo is refused when the protected folder can't be trusted**: before, without the saved originals it wrote the Windows defaults. The window now says it when that folder failed or was set aside; until now it was only in the log.
- **The protected folder moves** from `%ProgramData%\OptiEleven\secure` to `%ProgramData%\OptiEleven.secure`: inside the open folder, another account could swap it while the panel was open. Your undo backups are moved the first time you open OptiEleven as administrator. OptiEleven 2.3.0 and older don't look there: undo what you want to undo before going back to one of them. If both folders have something, neither is touched and the window says it. The panel notes in `HKLM\SOFTWARE\OptiEleven` that the folder is its own, so one planted by another account is never used.
- Two panels open at once no longer lose each other's undo backups, and opening the second one can't set the protected folder aside.
- A file planted in `C:\ProgramData\GamingPanel` or `C:\ProgramData\OptiEleven` by another account can no longer keep the panel from opening. The theme of the old Gaming Panel is no longer imported.
- As administrator, PowerShell modules load only from Windows and Program Files, and no compiled helper is kept on disk. A notice appears if another account can change OptiEleven's own files.
- **Faster start**: the tweak rows and the live monitor are made once the window is on screen: about 0.4 s less work before it (measured piece by piece on one PC, not the whole start).
- Clearer start errors: `OptiEleven.exe` opened from inside the zip, PowerShell restricted by a company policy, and any other failure (what happened and where the log is, without a stack trace). A 32-bit PowerShell opens the panel in the 64-bit one.
- `panel.log` starts again at 1 MB and keeps the previous one as `panel.old.log`.
- Updates: a power cut right after the new version goes in no longer loses the way back to the previous one.
- Release builds: GitHub actions pinned by commit, read-only access by default, and a separate job that can only create the draft release.
- **Uninstaller**: a file in use while leftovers are removed never loses the backup copy; a partly removed item stays in the copy and Restore puts back only what is missing, never over a file that changed. Restore writes only the program's own registry key, files and service (a `.reg` outside that key is refused) and says when a restart is needed. Copies of what was removed are at the top, folded, with Restore on the success notice; History has "See copies". Clearer levels ("Theirs for sure / Probably theirs / May belong to another program"), a real link to the program's own uninstaller, keyboard and Narrator names. An extra question when a machine-wide uninstaller sits outside Program Files or Windows. The real Downloads and Saved Games folders, `Program Files (Arm)` and `OptiEleven.secure` are never offered as leftovers.
- **Can my PC run it?**: a one-line verdict above the table; the game name comes from My games without searching on its own; clearer Steam choices; ARM64 PCs and Adreno graphics are recognised.
- **Check a file**: messages appear under the box and are read aloud; a Defender scan that failed is no longer shown as a threat; threat names are found on Windows in any language; "Show in Explorer" when a threat is found; Enter searches.
- **Cleanup and Disk space** never follow junctions or symbolic links (checked again right before each delete), and "Delete for good" removes a link inside a folder without entering it. Cleanup restarts only the services it stopped.
- **Undo and tweaks**: a service set back to Automatic is started again; Ultimate Performance reuses its own plan and goes back to Balanced if the old plan is gone; tweaks that can't be undone are no longer counted as undone; native commands (powercfg, ipconfig) are checked; the Recommended app list removes only Microsoft apps (no Teams, Outlook, To Do or third-party apps). If the restore point you asked for fails, the panel asks before applying; with `-NoGui -Preset` it stops with exit code 2.
- **Gaming session**: "Finish and restore" says what it could not restore and lets you try again; turning off high-performance GPU for a game puts back your previous choice. The previous DNS is kept in History. Repair console texts are translated.
- **Faster**: the live monitor does about 50 ms of work per update instead of about 850 ms and pauses while the window is minimized; checking which tweaks are applied reads the registry and services about 30 times faster; a click on an app tweak no longer waits about 0.2 s; Free memory freezes the window about 0.8 s less; the PC page and Can my PC run it? read the processor about 1 s faster. (Measured piece by piece on one PC, not in the window.)
- Messages that said "Expert mode" now name the real switch, "Show technical details".
- **README**: what can't be undone, common problems (antivirus false positives: check the SHA256 and report it, never turn the antivirus off), how to report a problem with "Copy for a report", and every connection the panel makes. Issue forms: an antivirus report form, and the bug form asks for the "Copy for a report" text.

## 2.3.0 (2026-12-10)

- **Can my PC run it?** (Optimize): a game's requirements, from the Steam store or pasted, next to your PC's RAM, disk, Windows, 64 bits and video memory. Steam is only contacted when you press Search and allow it once; your hardware is never sent. Also opens from My games.
- **Check a file**: the SHA-256 of any file, its VirusTotal page opened in your browser, and a Microsoft Defender scan of just that file that moves or deletes nothing. Also looks up a link, domain or IP on VirusTotal. OptiEleven sends nothing itself and needs no key; the file is never uploaded.

## 2.2.0 (2026-12-10)

- **Install apps in fewer clicks**: the panel installs and updates the chosen apps in the background, with no separate console, and shows the state of each one on its card.
- When an installer refuses administrator rights, it retries by itself without them; apps that only install for the user get a second try in user scope.
- Clear reasons when an app fails: in use, busy, disk full, no network, not found, blocked by policy, hash mismatch, or a restart needed.
- The app installer `.exe` for another PC does the same, and closes by itself when everything installed.
- Works with any winget version.

## 2.1.0 (2026-11-30)

- **Uninstaller** (Clean up): runs the program's own uninstaller, finds its leftovers in three levels and removes them keeping a copy that can be restored. Also removes programs whose uninstaller is broken. Uninstalls without the program's own window when the installer allows it.
- **Read-only without administrator rights, for real**: freeing memory, cleanup, startup and game switches, app installs, DNS flush, disk deletes, two repairs and restarting Explorer worked without them. Every change now asks first, and a test checks that none is missing.
- A color per category in the menu, pages, cards and tweaks; a colored health ring with a soft glow; cards lift on hover.
- Faster start: the tweak check runs in the background, so the window no longer freezes for seconds when it opens.
- Fix: hovering a part of the ring no longer shows the total score with that part's label.
- Teal logo everywhere: the exe and window icon, the website and the README.
- The window icon is set again; a merged line in 2.0 skipped it.
- Code comments are in English.
- Release pipeline: optional signing through SignPath Foundation on tags, builds on `main`.
- New website, English by default.

## 2.0.0 (2026-11-27)

OptiEleven grows from a gaming optimizer into a Windows 11 toolkit.

- New Home: a 0-100 PC health ring (privacy, performance, space, startup) and a **Free up memory** button that frees RAM and temp files without changing any tweak.
- New design: native Fluent look with Mica, light and dark, Segoe UI Variable and Fluent icons, a teal accent and shorter text everywhere.
- New menu by category (Optimize, Privacy, Clean up, Install, Network, Repair, System) and **Ctrl+K** search.
- **History**: every change with its date and what it changed before and after, with undo per tweak. Tweaks applied with 1.x stay undoable.
- `OptiEleven.exe` launcher and prebuilt native code; the one-line install checks the zip against `SHA256SUMS.txt`.
- Each tool and each tweak is its own file, loaded on start.
- Automated tests and a release pipeline on GitHub Actions.
- New website and command: `irm optieleven.app | iex`.

## 1.9.0 (2026-11-25)

- Disk space: select one or several files and folders (Ctrl/Shift), and act on them from a toolbar or right-click menu: open, show in File Explorer, copy path, terminal, properties, refresh, move to Recycle Bin, delete permanently.
- System folders and whole drives can't be deleted from there.

## 1.8.0 (2026-11-25)

- Disk space as a WinDirStat-style tree with a share bar, percent, size, files and date, plus an extensions panel.
- Scans a full C: drive in about 15 seconds without admin rights.

## 1.7.0 (2026-11-25)

- New Disk space page: the folders and files that take the most space on each drive.

## 1.6.1 (2026-11-25)

- Cleanup and Boost FPS show a progress window inside the panel.
- Fixed: updating with the panel open could leave the installation half-deleted.
- Fixed: progress bars stayed empty until the end.

## 1.6.0 (2026-11-25)

- Cleanup deletes in the background with live progress.
- Loading spinners for pages that take a moment to open.

## 1.5.2 (2026-11-25)

- Fixed: Cleanup crashed after freeing more than 2 GB.
- An error inside a button no longer closes the panel.

## 1.5.1 (2026-11-24)

- The taskbar shows the OptiEleven logo instead of the PowerShell icon.
- Fixed an error when closing with the booster still on.

## 1.5.0 (2026-11-24)

- New Home page, Expert mode (formerly Pro view), "Tweaks" naming in English and category filters that wrap.

## 1.4.0 (2026-11-24)

- Redesign with a violet theme, the Inter font and animations.
- Create installer builds a single `.exe`, like Ninite.
- More cleanup items: browser, Discord and Steam caches and Windows logs.
- Fixed: Cleanup never finished measuring sizes in 1.2 and 1.3.

## 1.3.0 (2026-11-24)

- Install apps lists 107 apps, 98 with their own logo, including a new Peripherals group.

## 1.2.0 (2026-11-24)

- Opens in about 3 s instead of 8-12 and no longer freezes.
- Install apps with search, install-all and a one-file installer.
- Network speed test powered by speed.cloudflare.com.

## 1.1.0 (2026-11-24)

- Pro view, more color per category, and Recommended / Advanced buttons with a start notice.

## 1.0.0 (2026-11-23)

- First release: 60 reversible tweaks in 8 categories with presets and a preview of every change, Boost FPS, Game Booster, My games, Install apps, Startup, Cleanup, Network, Repair, Hardware and profiles.
