# OptiEleven manual

What does not fit in the [README](../README.md): updates, permissions, the command line and uninstalling. [Español](manual.es.md)

## Coming from 2.9

There is nothing to do. Version 2.9 updates itself to 3.0, and if 3.0 does not open on your PC, 2.9 comes back. 3.0 can undo the changes that 2.9 made, and keeps your measurements and your Claude key.

## Updates

OptiEleven looks for a new version once a day, tries it out of sight and installs it when you close the window. If the new version does not open, you keep the one you have. Turn it off in **Settings** > **Update by itself**.

## One administrator prompt

The window has no administrator rights. A second program, `OptiEleven-Admin.exe`, makes the changes, and it only accepts a closed list of them. Windows asks when you install. After that, a task in Task Scheduler opens that program without asking.

To be asked at every change, turn on **Settings** > **Ask for permission every time**. If your User Account Control is at **Always notify**, OptiEleven respects it and makes no task. [SECURITY.md](../SECURITY.md) explains what this means.

## Command line

```text
OptiEleven-Console --status                        the state of each tweak, changes nothing
OptiEleven-Console --preset recommended|advanced   turns on what is off (as administrator)
OptiEleven-Console --profile profile.json          the file that Settings saves (as administrator)
```

The program is in `Program Files\OptiEleven\app`. It asks nothing, leaves out what has no undo, and changes nothing if Windows cannot make a restore point. Close the window first. It answers 0 when all went well, 1 when it could not begin, 2 without a restore point and 3 when a tweak failed.

## Uninstall

First undo, from **Undo changes**, the tweaks that you want back: taking the app out leaves them as they are. Then go to Settings > Apps > Installed apps > OptiEleven > **Uninstall**. Your preferences, keys and measurements go too.

The history and the undo copies stay in `%ProgramData%\OptiEleven` and `%ProgramData%\OptiEleven.secure`, so a new install can still undo. Delete those two folders if you do not want them.
