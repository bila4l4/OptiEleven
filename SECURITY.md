# Security policy

OptiEleven runs as administrator and changes system settings, so security reports matter.

## Supported versions

Only the latest release gets fixes. OptiEleven updates itself since the release after 2.3.0; for older copies, open the latest `OptiEleven-Setup.exe` or run `irm optieleven.app | iex` again.

## Reporting a problem

Please don't open a public issue. Report it privately on GitHub: **[Security → Report a vulnerability](https://github.com/bila4l4/OptiEleven/security/advisories/new)**.

Include what you found, how to reproduce it, and which version and Windows build you used. You'll get an answer within a few days. Once there's a fix, it ships in a new release and the advisory is published, with credit to you if you want it.

## The window and the administrator program

- The window has no administrator rights. It asks `OptiEleven-Admin.exe` for things through a pipe, and that program first checks that the other end is the `OptiEleven.exe` beside it.
- What the window can ask for is a closed list. No request carries a command to run. To take out a program it runs what that program left in the part of the registry that only administrators can write.
- After the installer, a task in Task Scheduler (`OptiEleven\Panel <your SID>`) opens `OptiEleven-Admin.exe` without a prompt. It only starts the one in `Program Files\OptiEleven\app`, where only administrators and SYSTEM can write.
- A program that runs as your user could still press the buttons of the window, as you can. It gets no more than what OptiEleven offers. If you prefer that Windows asks each time, turn on **Ask for permission every time** in Settings. With User Account Control at **Always notify** there is no task either.
- What goes to `Program Files` never comes from a folder that other programs can write. The installer unpacks its own zip there, and updates are downloaded by `OptiEleven-Admin.exe` straight into the protected folder. They must have the hash of `SHA256SUMS.txt`, the version that the release says, and the same signer as the installed copy if that one is signed.

## What it writes and what it opens

- `%ProgramData%\OptiEleven.secure` has what undo needs. Only administrators and SYSTEM can write there.
- `%ProgramData%\OptiEleven` has the history. Only administrators can write there, and every account of the PC can read it. Undo uses nothing from it.
- What is of each person, like the preferences and the measurements, is in `%LOCALAPPDATA%\OptiEleven\data`.
- Links, pages of Settings, folders and your files are opened by the window, which has no administrator rights.

## What it doesn't protect from

- A program that already runs as your user in an administrator account has other known ways to get past User Account Control at its default level. Microsoft doesn't treat that prompt as a security boundary, and neither does this list.
- An update is compared with the `SHA256SUMS.txt` of the same GitHub release. That shows that the file arrived whole, not who published it.

## What counts

For example: a way for a program without admin rights to make OptiEleven change something as administrator, scripts that run without the checks described in the README, the installer or the install command running something other than the published release, the optional AI receiving more than the list in **Undo changes** shows or doing more than ticking fixes already in the plan, or a remote answer (the Steam store, the Claude API) that makes OptiEleven run code, change settings or write files. A tweak that does what its description says is not a security problem, but tell us in a normal issue if the description is wrong.
