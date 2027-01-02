# Contributing to OptiEleven

Thanks for helping. Issues and pull requests in English or Spanish are both fine.

## Reporting a bug

Open an issue with:

- Your Windows version (Settings → System → About, or `winver`).
- What you did and what happened.
- The version of OptiEleven (it is in **Settings**), and what **History** says if it is about a tweak.

## Adding or changing a tweak

Each tweak is one file: `OptiEleven/tools/tweaks/<category>/<id>.tweak.json`. The programs are built with all of them, sorted by `order`.

- Fields: `id`, `kind` (`"tweak"`), `category` (the tab it goes in), `order`, `name` and `summary` (each `{ "es": "...", "en": "..." }`), `risk` (`safe`, `moderate` or `advanced`), `presets` (`recommended`, `advanced`), `requiresAdmin`, `reboot`, `reversible`, `undo` and `actions`.
- `actions` is a list of `{ "registry", "name", "type", "value", "default" }`, `{ "service", "startup", "default" }` and `{ "task" }`. The engine saves the current state before applying and restores it on revert, so these need no code. `"undoOnly": true` on an action means that an older version made that change and this one doesn't: it is never applied, but a backup from then still puts it back.
- To take a tweak out of the catalog, don't delete its file: set `"retired": true`, empty `presets` and say why in `retiredWhy` (`{ "es", "en" }`). Only people who have it applied still see it, to undo it.
- If a tweak needs code (power plans, app removal…), it goes in `rs/core/src/special/`, by the `id` of the tweak.

Every tweak must be reversible, or set `"reversible": false` and say why in `undo.note`. A tweak that can't be undone never goes in a preset. The tests refuse a file with a missing field or a repeated `id`.

Please include in the PR:

- What it changes and why it helps (a source is great).
- What it breaks, if anything. That text goes in the description users read.
- That `cargo test` passes, and that you applied and reverted the tweak on a real machine or VM.

## The code

`rs/` has the programs and `rs/core` what they share. [docs/architecture.md](docs/architecture.md) says what each part does. `cargo run --manifest-path rs/Cargo.toml -p optieleven-app --features optieleven-app/demo -- --demo` opens the window with an invented PC: it reads nothing and changes nothing. The tests marked `#[ignore]` change Windows and only run on GitHub.

## Translations

The interface text is written in Spanish (code comments are in English), and `OptiEleven/lang/<code>.json` translates it:

- `"strings"`: exact Spanish text → translation.
- `"patterns"`: `[regex, replacement]` for sentences with numbers or names. In the replacement, `$1` copies a group as is and `@1` translates it too.

To add a language, copy `lang/en.json` to a new file named with the language code (for example `de.json`), set `"name"` (for example `"Deutsch"`) and translate the values. Leave the keys alone. The language shows up in the language menu automatically, and a Windows in that language uses it. A new text goes to every file: the tests list what is missing in `en.json`, `fr.json` and `ar.json`.

## Building and releasing

`build/Build3.ps1` makes the package, the same way on your PC and in CI. It needs Rust and an internet connection:

```powershell
powershell -ExecutionPolicy Bypass -File build\Build3.ps1 -Version v3.2.1
```

The version has to be the one in `rs/Cargo.toml`. It builds the programs, adds the libraries of the window, PresentMon and the licenses, and writes `dist/OptiEleven.zip`, `dist/OptiEleven-Setup.exe` (the same zip inside a small program) and `dist/SHA256SUMS.txt`. It installs nothing.

`.github/workflows/rust.yml` runs the tests on each push: the programs, the window, installing and updating, and the comparison with 2.9. `.github/workflows/release.yml` builds the package on `windows-latest` for pushes to `main`, pull requests, manual runs and tags `v*`, and tries its installer. A tag also creates a **draft** release with the three files. Installed copies update only when somebody publishes it.

### Signing

Signing is optional. With no secrets the build prints `signing skipped (no certificate)` and succeeds, so forks work. `Sign.ps1` signs the `.exe`, `.dll` and `.ps1` files with `signtool` (SHA256 and a timestamp) and fails unless Windows reports every signature as Valid. `OptiEleven-Apps.exe` is left unsigned, because **Create installer** adds each person's list to it. Set these repository secrets for one mode:

- **Azure Artifact Signing** (formerly Trusted Signing), the simplest option if you qualify: Microsoft [gives public trust](https://learn.microsoft.com/azure/artifact-signing/quickstart) to individuals only in the United States and Canada, and to organizations in more countries, the European Union among them. `AZURE_SIGNING_ENDPOINT`, `AZURE_SIGNING_ACCOUNT`, `AZURE_SIGNING_PROFILE`, plus `AZURE_TENANT_ID`, `AZURE_CLIENT_ID` and `AZURE_CLIENT_SECRET` for an app registration with the *Trusted Signing Certificate Profile Signer* role. The workflow installs Microsoft's signing client from NuGet.
- **PFX**: `SIGN_PFX_BASE64` (the .pfx as base64) and `SIGN_PFX_PASSWORD`. Since June 2023 public CAs only issue code-signing keys on hardware (a token or HSM), so you can't get a new public .pfx; this mode is for older certificates or a private CA.

Optional: `SIGN_TIMESTAMP_URL`. Once releases are signed, the one-line command refuses an installer whose signature isn't valid.

- **SignPath Foundation** (not in use yet: until then releases are unsigned): free signing for open source, done by SignPath's service, not by `Sign.ps1`. On tags `v*` the workflow uploads the unsigned zip, sends a signing request and waits, then replaces the zip with the signed one, checks every signature and rewrites `SHA256SUMS.txt`. Set the secret `SIGNPATH_API_TOKEN` and the repository variable `SIGNPATH_ORGANIZATION_ID`. Optional variables: `SIGNPATH_PROJECT_SLUG` (default `OptiEleven`) and `SIGNPATH_SIGNING_POLICY` (default `release-signing`). The artifact configuration to paste into SignPath, with the slug `app3`, is in [.signpath/app3-configuration.xml](.signpath/app3-configuration.xml). The installer needs a second one, with the slug `setup`, from [.signpath/setup-configuration.xml](.signpath/setup-configuration.xml): it is built from the signed zip and signed in its own request.

If neither Azure nor SignPath is possible:

| Option | Who | What to know |
|---|---|---|
| [Certum Open Source Code Signing in the Cloud](https://shop.certum.eu/open-source-code-signing-on-simplysign.html) | Individuals with an open source project | The key stays in Certum's cloud and is used through its SimplySign app. `Sign.ps1` has no mode for it, and whether it can sign in GitHub Actions without a person is not tested. |
| OV certificate from a public CA | Companies, and individuals with some CAs | The key comes on a token or in the CA's cloud, so it needs a machine with the token or the CA's own tool. |
| EV certificate | Companies | Costs more, and [no longer skips SmartScreen](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options): not worth it for that. |

**Changing certificate.** A signed copy installs an update only if it has the same signer or one listed in `$OESigners` in `OptiEleven/Update.ps1`. To change certificate, or to hand the project over to somebody who signs with their own:

1. Add the exact Subject of the new certificate to `$OESigners` and publish that release signed with the current one.
2. Leave time for people to update. A copy that skips that release refuses the later ones and has to be installed again by hand.
3. Publish with the new certificate. Take the old Subject out when it will not sign again.

## Architecture

[docs/architecture.md](docs/architecture.md), one page: which programs run, how OptiEleven becomes administrator, how it updates and how it will leave Windows PowerShell 5.1.

## Style

- PowerShell 5.1 compatible (no `??`, `?:` or `&&`).
- Save `.ps1` files as UTF-8 **with BOM**, or PowerShell 5.1 breaks accented characters.
- Keep UI text short and plain. Say what a setting does and what it costs.
