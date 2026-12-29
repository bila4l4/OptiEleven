# What OptiEleven changes in this library

This folder is `windows-reactor` 0.101.0 as published on crates.io (Microsoft, MIT or Apache 2.0;
both licences are here), with a few small additions that the published version does not have, and one change.
`rs/Cargo.toml` puts it in the place of the published one with `[patch.crates-io]`.

| Addition | Why | Where |
|---|---|---|
| `WindowVisuals::right_to_left(bool)` | Arabic: the content of the window and its dialogs go from right to left | `src/window.rs`, `src/native/winui/window/mod.rs`, `src/native/winui/content_dialog.rs` |
| `ACCENT` | The accent colour of the controls is the one chosen in Settings, not always the one of Windows | `src/lib.rs`, `src/native/app_shim.rs` |
| `AutoSuggestBox::on_query_submitted` | The search opens a result with a click, with Enter and with the magnifying glass. The event that the library had is also sent when the arrows go over a suggestion | `src/generated.rs`, `src/generated_declarations.rs`, `src/native/generated.rs`, `src/native/bindings.rs` |
| `AcceleratorKey::K` | Ctrl+K goes to the search | `src/declaration.rs`, `src/native/winui/objects.rs`, `src/native/bindings.rs` |
| `SetFlowDirection` | The call to Windows that the first one needs | `src/native/bindings.rs` |
| `SetAllowFocusWhenDisabled` | A button or a switch that turns off while it works keeps the keyboard. In the published version it goes to the next control | `src/native/winui/objects.rs`, `src/native/bindings.rs` |
| The name of the rows of a `ListView` | A row with a drawing had no name, and a screen reader said nothing. Now it is the text of its `DataItem` | `src/native/winui/relations.rs` (`list_template`) |

The change: a picture that no control shows any more is let go (`ImageCache::prune` in
`src/native/winui/images.rs`). The published version keeps each one while the app has its bytes, about
1 MB of graphics memory for each cover of a game.

## To move to a newer version

1. See the changes: `diff -r <folder of the published 0.101.0> rs/reactor`.
2. Put the newer version here and make the same changes, or remove this folder and the
   `[patch.crates-io]` lines if the newer version already has these options.
3. Open `OptiEleven.exe --demo ar` and look at the window and at a dialog.
- `UNSEEN` (`src/lib.rs`, `src/native/winui/window/mod.rs`, `placement.rs`, `bindings.rs`): a window that opens far from every screen. `OptiEleven.exe --check` uses it to know that a new version opens before it goes in.
