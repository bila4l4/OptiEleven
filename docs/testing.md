# Testing a fresh install

A checklist to install and try OptiEleven from scratch, as a new user would, without help. Write down anything that confuses you or takes more than a few seconds to find: that's what we want to fix.

## 1. Get a clean Windows 11

Pick one:

- **Windows Sandbox** (Windows 11 Pro): turn it on in *Turn Windows features on or off → Windows Sandbox*, then double-click [`tools/OptiEleven.wsb`](../tools/OptiEleven.wsb). It's a clean, throwaway Windows that is deleted when you close it. It has no winget, so skip the Install apps step there.
- **A virtual machine** (Hyper-V *Quick Create*, VirtualBox or VMware) with a fresh Windows 11.
- **A spare PC**. Create a restore point first.

Note the Windows edition, version and build (`winver`).

## 2. Install

- [ ] Open **optieleven.app** in a browser. Is it clear what OptiEleven is and how to get it?
- [ ] Click **Download**, open the file and accept the administrator prompt. OptiEleven opens. How long did it take?
- [ ] Note any warning: SmartScreen, antivirus. Write down the exact text.
- [ ] Close the window and open it from the Start menu: no administrator prompt, and it opens as you left it.
- [ ] Click the Start menu entry five times in a row: one window opens.
- [ ] On another clean Windows, use the command: **Copy**, right-click Start > **Terminal**, paste and press Enter.

## 3. First look

- [ ] Home says what matters most and shows four rings. Is it clear what to press?
- [ ] Without help, find how to free up space, and how to know why the PC restarted.
- [ ] Switch the language (English, Spanish, French, Arabic) and **light / dark**. Everything is translated and readable.
- [ ] Press **Ctrl+K** and search for "disk".

## 4. Everyday tasks

Try each one without reading the README first.

- [ ] **Check and repair:** run the check, press a part of the drawing, and ask the AI to explain the report.
- [ ] **Apply and undo a tweak:** in **Optimize**, turn on *Show file extensions*. File Explorer shows them. Undo it from **Undo changes**.
- [ ] **Free up space:** wait for the scan, then clean the ticked items. The freed size shows.
- [ ] **Programs:** install one small program, for example 7-Zip, and uninstall it.
- [ ] **Protection:** choose the installer that you downloaded.
- [ ] **Check and repair > Internet:** run the speed test.
- [ ] **Programs > From Windows:** open three of them. In **Settings**, turn on the floating bar.
- [ ] The icon next to the clock: open its window and go through its six parts.

## 5. When you say no

- [ ] Turn on **Settings** > **Ask for permission every time**, change a tweak and say no to Windows. OptiEleven says that nothing changed.

## 6. Update

- [ ] Install the version before, open it and wait. The new one goes in when you close the window.

## 7. Remove it

- [ ] Undo the tweaks you want back.
- [ ] **Settings** of Windows > **Apps** > **Installed apps** > OptiEleven > **Uninstall**. `C:\Program Files\OptiEleven`, the icon, the shortcut and the task `OptiEleven` in Task Scheduler are gone.

## Report what you found

Open an [issue](https://github.com/bila4l4/OptiEleven/issues/new/choose) with the Windows version, how you installed it, the step, what you expected and what happened.
