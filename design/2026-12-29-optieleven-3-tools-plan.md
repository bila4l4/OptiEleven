# OptiEleven 3.0, step 7: the rest of the tools

The owner asked on 2026-12-29, before going to sleep, to put in 3.0 every option that 2.9 has, and to decide what suits best. This plan argues from `2026-12-28-optieleven-3.md`. Nothing here is released, and nothing goes to `main`.

## Rules for all of them

- The logic is in `core`, without window code, and is tested on a made-up Windows. What changes the real Windows is only tested on GitHub runners.
- The window has no administrator rights. The administrator program accepts only a closed list, and checks every name again.
- What belongs to the person (their temporary files, their browsers) is done without the administrator program.
- What has no way back says so before, and asks once.
- Little text. Each page has one main button, and answers with a number or a word.
- Spanish, English, French and Arabic.

## The menu

| Page | What it has | In 2.9 |
|---|---|---|
| Home | The PC now (processor, graphics card, memory, disk), free memory, and the one thing that matters | Home, Hardware |
| Check my PC | Done in step 6 | Check, Hardware, Crashes |
| Optimize | A new tab: what opens with Windows | Startup |
| Games | Two new tabs: session and FPS | Game session, Measure FPS |
| Check a file | Done in step 5 | Check a file |
| Clean up | Junk, large and duplicate files, disk space | Cleanup, Large and duplicates, Disk space |
| Programs | Install and uninstall, with what they leave behind | Install apps, Uninstaller |
| Repair | Starts from what the person sees; Windows and network | Repair, Network and DNS |
| History | Done | History |
| Settings | Save and load the settings, technical details | Profiles, backups, Expert mode |

The icon next to the clock, the installer and the update from 2.9 are step 8.

## Order

1. What opens with Windows.
2. Clean up.
3. Programs.
4. Repair and network.
5. Session and FPS.
6. Home, and the rest of Settings.

Each one ends with its tests, its texts in four languages, a look at the window with the made-up Windows, and a commit. GitHub runs after each group.

## What each one decided


**Programs that open with Windows.** Any of them can be turned off, not only the ones that are gone.

**Clean up.** Only the Recycle Bin asks before it is emptied. Sizes that the window may not read say "seen when cleaning". One look at the disk serves the large files, the copies and the blocks. From there things go only to the Recycle Bin: "delete for good" of 2.9 is left out.

**Programs.**
- Three tabs in one page: install, update, uninstall. The apps of the Store are in the same list as the rest.
- A program of only one person is handled without an administrator, so what it left for everybody (a firewall rule, a Prefetch file) is not offered.
- An uninstaller outside Program Files and Windows is run without rights, and Windows asks. The other way, any program could leave its own file there and wait.
- Only what is surely of the program is ticked. Of a part that others may need (Visual C++, .NET, drivers), nothing is.
- The installer for another PC of 2.9 needs its stub and comes back with the installer of 3.0 (step 8).

**Repair.**
- The page starts from what goes wrong ("Updates fail or get stuck"), not from the name of the tool.
- Three tabs: repairs and battery, network and Internet, crashes and restarts.
- The network reset, Windows Update and the icons ask before they start, because something of the person closes or is lost.
- Emptying the DNS cache goes through the administrator program, like the other repairs of Windows.
- The search also finds the parts of the tools, by the name and by the problem ("bsod", "mbps").

### Game session and FPS

- Games has three tabs: my games, game session, measure FPS.
- The session only lists the programs that are open now, with the memory that they use. 2.9 listed all of them.
- Without the permission of administrator, the session still closes the programs and says what it did not do.
- "Free up memory" works without a session and without permission: only the programs of the person.
- PresentMon ships with the app instead of being downloaded: no question and no wait. It adds about 1 MB, and its license goes in the installer (step 8).
- The measures are of the person: they are in the folder of the preferences, and deleting them asks first.
- New against 2.9: the FPS of each second, and a measure can be cancelled.

### The first page and the settings

- Home does not greet the person by name and has no score. It says the one thing that matters, with one button.
- New against 2.9: it says when Windows has changed tweaks back, and puts them on again with one button; the last game, with Play.
- The processor has no temperature: reading it needs a driver (the same decision as in the check of the PC).
- Loading a profile only turns things on. In 2.9 it also turned off what the file did not have.
- "Restart the Explorer" of 2.9 is the repair of the icons.
- The log of 2.9 ("Activity") is not a page: the history with the technical details takes its place.
- The hardware page of 2.9 is the tab "Parts" of the check, with the button that copies it. Its gaming check is part of the points, now also with a laptop on battery.
- The forgotten downloads of 2.9 go before the large files.
- In a narrow window the tabs of Optimize have shorter names, so that the five of them fit.
