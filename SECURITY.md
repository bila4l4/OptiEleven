# Security policy

OptiEleven runs as administrator and changes system settings, so security reports matter.

## Supported versions

Only the latest release gets fixes. OptiEleven updates itself since the release after 2.3.0; for older copies, open the latest `OptiEleven-Setup.exe` or run `irm optieleven.app | iex` again.

## Reporting a problem

Please don't open a public issue. Report it privately on GitHub: **[Security → Report a vulnerability](https://github.com/bila4l4/OptiEleven/security/advisories/new)**.

Include what you found, how to reproduce it, and which version and Windows build you used. You'll get an answer within a few days. Once there's a fix, it ships in a new release and the advisory is published, with credit to you if you want it.

## Opening without a prompt

Since 2.7.0 the installed copy asks for administrator once and then opens through a task in Task Scheduler (`OptiEleven\Panel <your SID>`), so any program you run can start it too. What keeps that from being a way in:

- The task only starts `Program Files\OptiEleven\app\OptiEleven-Admin.exe`, which opens `OptiEleven.exe` beside it. Only administrators and SYSTEM can write in that folder; your own user can't, without a prompt.
- The task passes on a page of the panel, or a Boost with names of apps that are looked up in the panel's own list. Any other argument is dropped. No file, command or setting can be chosen from outside.
- `OptiEleven-Admin.exe` (`launcher/admin.c`) is a small native program: it drops all the environment variables it gets, which any program of the user can change, and gives `OptiEleven.exe` new ones worked out from Windows. .NET would load the DLL named in some of them (`COR_PROFILER`) before running a line of ours, so 2.7 and 2.8, whose task started `OptiEleven.exe` itself, were open to that. Without the variables .NET looks for the same names in the registry of the user, so `OptiEleven.exe` and the programs it opens get `COR_ENABLE_PROFILING=0`, which wins over the registry. The new version removes those tasks the first time it opens as administrator.
- What goes to `Program Files` never comes from a folder that other programs can write: the installer unpacks its own zip there, and a copy opened from your folder downloads its release again and checks it against `SHA256SUMS.txt`.
- The launcher works out the environment variables again before it runs any script, because any program of the user can change them. PowerShell modules come only from the folders of Windows and Program Files, also in the consoles it opens and in the uninstaller.
- With User Account Control at **Always notify**, or with **Open without asking every time** turned off in the gear menu, there is no task and Windows asks every time.

### In 3.0 (not released yet)

The task and the folder are the same. What changes:

- The window has no administrator rights. It asks `OptiEleven-Admin.exe` for things through a pipe, and that program first checks that the other end is the `OptiEleven.exe` beside it, for the same person.
- What the window can ask for is a closed list. No request carries a command to run. To take out a program it runs what that program left in the part of the registry that only administrators can write.
- A program that runs as your user could still press the buttons of the window, as you can. It gets no more than what OptiEleven offers. If you prefer that Windows asks each time, turn on **Ask for permission every time** in Settings.
- Updates are downloaded by `OptiEleven-Admin.exe` straight into the protected folder. They must have the hash of `SHA256SUMS.txt`, the version that the release says, and the same signer as the installed copy if that one is signed.

## What it writes and what it opens

- `%ProgramData%\OptiEleven.secure` has what undo needs. Only administrators and SYSTEM can write there.
- `%ProgramData%\OptiEleven` has the log, the history and the preferences. Since 2.9.0 only administrators can write there too, and every account of the PC can read it. A folder that another account could change is renamed to `OptiEleven.untrusted-<date>`; the preferences and the history in it are read as plain text and written again in a new one, and no link is followed. Undo uses nothing from it.
- Without administrator rights, the panel writes in `%LOCALAPPDATA%\OptiEleven\data` instead.
- Links, pages of Settings, folders and your files open through File Explorer, without the administrator rights of the panel. So does the terminal of **Disk space**.

## What it doesn't protect from

- A program that already runs as your user in an administrator account has other known ways to get past User Account Control at its default level. Microsoft doesn't treat that prompt as a security boundary, and neither does this list.
- An update is compared with the `SHA256SUMS.txt` of the same GitHub release. That shows that the file arrived whole, not who published it.

## What counts

For example: a way for a program without admin rights to make OptiEleven change something as administrator, scripts that run without the checks described in the README, the installer or the install command running something other than the published release, the optional AI receiving more than **See what is sent** shows or doing more than ticking fixes already in the plan, or a remote answer (the Steam store, the Claude API) that makes OptiEleven run code, change settings or write files. A tweak that does what its description says is not a security problem, but tell us in a normal issue if the description is wrong.
