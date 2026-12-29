# OptiEleven 3.0: decisions taken by the builder on 2026-12-29

The owner asked for every option of 2.9 and left the decisions to the builder. All of these can change. After each one, what it costs if it was wrong.

## Check my PC and the AI

- Turning off a program that opens with Windows goes through the administrator program, with undo and history. Cost: one permission question more.
- Only the graphics card shows its temperature. The processor's needs a driver of its own. Cost: the second mockup had it.
- Memory integrity is not a point to fix, because turning it on costs FPS. It is shown in Parts.
- Claude is called without its library, to stay light. Cost: we follow the changes of its API.
- The jobs of Defender leave no line in History. There is nothing to undo.
- Each question to the AI stands alone. Cost: it does not remember the one before.
- The free AI gives 35 answers a day for everybody. Cost: with many users it runs out early.
- The Claude key saved in 2.9 keeps working.
- The card of the AI is under the drawing of the PC, and the list of what is read is beside it.

## Cleaning, disk and programs

- Any program that opens with Windows can be turned off.
- Only the Recycle Bin asks before it is emptied.
- Everything chosen in the disk pages goes to the Recycle Bin. The "delete forever" of 2.9 is gone.
- Nothing of Windows, of installed programs or of AppData can be sent to the bin from there. Duplicates inside games and programs are not offered.
- In the disk map, folders are chosen one by one. Files under 1 MB are only counted together. The summary is by kind of file, not by extension.
- Folders that the window may not read show their size when they are cleaned.
- Forgotten downloads are the ones made and changed more than three months ago, eight at most.
- Programs of one person are handled without administrator. Cost: the few remains that they leave for the whole PC are not offered.
- winget runs in the administrator program, or in the window when an installer refuses administrator.
- An uninstaller outside Program Files is run by the window, so that Windows asks about it.
- After removing a program, only what is surely its own is marked. Copies keep the format of 2.9.
- What is installed or removed without administrator leaves no line in History.
- The one-file installer for another PC appears only when its file is shipped (step 8).

## Repair and network

- Three tabs that start from what happens to the person. Repairs run without a console, with their progress.
- Only network, Windows Update and icons ask first.
- DNS changes on every cable or Wi-Fi adapter with a router, never on a VPN. What the person had written is kept and can come back.
- DNS speed is measured with a real question, not with a ping.
- The battery is shown in the window instead of the report of Windows. The speed test only starts when it is pressed.
- The Store and icon repairs leave no line in History.

## Games

- Three tabs: my games, session and FPS. PresentMon comes with the app instead of being downloaded.
- Freeing memory asks for no permission: it only touches the programs of the person, never the one in front.
- A session lists only what is open now. If the person refuses the permission, it still closes the chosen programs.
- A session that only closes programs leaves no line in History. One left on by 2.9 can be ended here.
- Measurements are kept in the folder of the person, and the ones of 2.9 are read the first time.
- "Play" is only for games of Steam.

## First page and settings

- The first page has no score and no greeting: only the one thing that matters most.
- Loading a profile only turns settings on, and leaves out the ones without undo. 2.9 also turned off what was not in the file.
- A restore point made by hand leaves no line in History.
- The activity log of 2.9 is replaced by History and the technical details.

## Icon and terminal

- The icon is a program of its own. Its window is the same app with `--small`, opened when it is asked for instead of kept hidden.
- There is one window of each kind. The choices made in 2.9 are kept. Opening with Windows by default is left to the installer.
- Programs that open with Windows are only in the whole window, not in the small one.
- The terminal program leaves out what has no undo, and does not work while the window is open. 2.9 applied all of it.

## Installer for another PC, accessibility and website

- `OptiEleven-Apps.exe` is one more program of the package. The app copies it and writes at its end the ids that were marked; it only takes ids of our list, so a changed file cannot make winget install something else.
- Its window is the one that Windows gives to every program (a task dialog), so the file stays small and needs no libraries.
- "Install" skips what this PC already has, and "Create installer" takes it too.
- A button that turns off while it works stays where it is with a ring beside it, so the keyboard does not jump. The tests of the window fail if something that the keyboard reaches has no name, or if two buttons of a page say the same.
- The website of 3.0 waits in `site/`, with its steps for the day of the release in `site/README.md`. `docs/` is the page of today and was not touched.
- The website keeps its design. The pictures are of the made-up PC of `--demo`, with drawn covers.

## Small things left for later

- With the largest text of Windows, "No data" under a cover is cut at the end, and the last tab of Optimize has to be slid.
- Two empty keys stay in the registry after undoing the priority of a game.
- Games of Riot and Xbox are not found by themselves. Games that are not on Steam have a drawn cover, and some covers of Steam are cropped.
- A third disk of a laptop is not in the drawing.
- Starting a check while a key is being written loses what was written.
- When what was pressed leaves the page (Allow, opening a game, closing a dialog that changes the page), the keyboard starts again from the menu. A button that only turns off keeps it.
- Arabic mixes "Windows" and "ويندوز".
- Measurements show the name of the program of the game, not the name of the game.
- The technical details of telemetry are a very long list.
