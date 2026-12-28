# What OptiEleven changes in this library

This folder is `windows-reactor` 0.101.0 as published on crates.io (Microsoft, MIT or Apache 2.0;
both licences are here), with three small additions that the published version does not have.
`rs/Cargo.toml` puts it in the place of the published one with `[patch.crates-io]`.

| Addition | Why | Where |
|---|---|---|
| `WindowVisuals::right_to_left(bool)` | Arabic: the content of the window and its dialogs go from right to left | `src/window.rs`, `src/native/winui/window/mod.rs`, `src/native/winui/content_dialog.rs` |
| `ACCENT` | The accent colour of the controls is the one chosen in Settings, not always the one of Windows | `src/lib.rs`, `src/native/app_shim.rs` |
| `SetFlowDirection` | The call to Windows that the first one needs | `src/native/bindings.rs` |

## To move to a newer version

1. See the changes: `diff -r <folder of the published 0.101.0> rs/reactor`.
2. Put the newer version here and make the same changes, or remove this folder and the
   `[patch.crates-io]` lines if the newer version already has these options.
3. Open `OptiEleven.exe --demo ar` and look at the window and at a dialog.
