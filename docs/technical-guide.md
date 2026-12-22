# RBX Tools technical guide

For download instructions and a plain-language introduction, see the [README](../README.md).

A small Windows desktop utility with a dark, red GBA-inspired interface. Built with Rust and GPUI.

## Features

The tool library opens **Steamy Friends** for Steam controls:

- **Restart Steam:** ask Steam to shut down, wait up to eight seconds, then relaunch. If it stays open, ask before forcing it closed. If Steam is already closed, start it. Steam is launched with `-cef-enable-debugging` so the offline/online controls work. Paused Steam restarts in Offline Mode. Steam launches through the existing Windows Explorer shell, using Microsoft's documented unelevated-launch pattern, so Steam never inherits elevation even if RBX Tools is started as administrator.
- **Stop network / Restore and reconnect:** switch Steam offline and back online through Steam's own client controls, without a restart or administrator rights. See [Steam offline/online switch](steam-offline-switch.md). Restored access alone never means online; the label waits for Steam to confirm login.

The application runs as the current user without an administrator prompt and automatically finds the exact path of a running `steam.exe` before trying its registry entries and standard install folders. It also allows manually locating `steam.exe`. A single-instance guard prevents conflicting application sessions.

### UI test view

Press **Ctrl+Shift+T** in the desktop app to enter or exit the UI test view. `cargo run -p rbx-desktop -- --ui-test` starts in it. The test controls select Tool Library or Steamy Friends, online/offline/connecting/blocked/stopped/missing Steam states, every toast (including stacked error and update), and Settings, startup update, or force-restart modals. Busy and update-error states are also available. **Hide controls** clears the controls from the preview while keeping a small toggle visible.

Buttons simulate their actions in this view. No Steam, network, file picker, GitHub download, or installation commands run. Toasts stay visible until dismissed. **Exit test view** restores normal operation. The activation instructions are also saved in `AGENTS.md` for future UI work.

### GitHub updates

The desktop app checks the latest stable release in `Coldobird/RbxTools` on startup and every six hours. An available update at startup opens a dialog with **Update** and **Cancel**; six-hour checks show a toast with an **Update** button instead. Update toasts stay visible until dismissed or another action starts. Cancel keeps the update available in Settings, which also provides **Check for updates** and **Update and restart**. The sidebar button always says **Settings**. Checks use GitHub's public release API without a token or OneDrive access. Connection and rate-limit errors appear in Settings.

An update downloads only `RBX-Tools.exe`, verifies GitHub's SHA-256 digest, size, and Windows x64 executable header, then stages a helper beside the running app. The helper waits for the original process to exit, replaces that same executable (including renamed portable copies), and restarts it. The prior executable is restored if replacement or confirmed startup fails. Preferences stay in the existing per-user configuration folder.

GitHub downloads that only contain the old OneDrive updater need one manual download of a release containing this GitHub updater. Subsequent updates can use the in-app button. Existing users with the shared OneDrive folder can also transition through the locally published installer. GitHub releases must include an uploaded `RBX-Tools.exe` with its SHA-256 digest; drafts, prereleases, older versions, and incomplete uploads are not installed.

### Restore on exit

Closing RBX Tools brings a paused Steam back online. Steam restart is a deliberate, one-time action, not something that can be undone on app exit. The application remembers its Steam path preference in its per-user configuration folder.

Steam status checks run in a separate, game-free helper process with a two-second deadline. A timed-out helper is terminated before another check can start. Missing responses retain the previous connection label for 30 seconds before showing **Last confirmed online/offline**; without a previous reading, the label changes from **Connecting…** to **Steam connection unavailable**. Polling pauses while hidden and starts a fresh 30-second grace period on resume. A busy query is retried for up to 30 seconds before reporting a pending error. Restore keeps **Restoring connection…** until Steam confirms online or 30 seconds pass. Blocked, running Steam shows **Steam offline**. Routine successful actions do not show toasts; failures and available-update notices remain visible.

## Development

Requirements: Windows 10/11 x64, Rust stable 1.100+ with the MSVC target, and Visual Studio C++ Build Tools with the Windows SDK, whose `fxc.exe` compiles GPUI's shaders. Building the installer needs NSIS 3 (`winget install NSIS.NSIS`).

```powershell
cargo run -p rbx-desktop
```

Building and running do not need elevation; the debug and release applications run as the current user.

### Protected Documents / OneDrive folders

On this machine Windows Controlled Folder Access prevents build tools from creating files under Documents. Use the included staging script; it copies source into `%LOCALAPPDATA%\RBXTools-build` and builds there without changing Windows security settings:

```powershell
./scripts/build.ps1 -Mode build
./scripts/build.ps1 -Mode check
./scripts/build.ps1 -Mode dev
```

The script prints the real build/output path, including any Windows packaged-app path redirection. `dev` stages a snapshot: edit the working source and re-run the script to stage updates.

Repeated builds copy only changed source files. Cargo uses its default CPU parallelism; set `CARGO_BUILD_JOBS` yourself to limit it on machines with less memory. `check` runs the tests.

CI has three jobs. `test` runs the tests and `cargo test-ui` from one debug build, and is the only one that runs on pull requests. `build` makes the release executable at the same time and uploads it as an artifact. `release` publishes it once both pass. Distribution builds retain size-focused Fat LTO and one codegen unit: tested alternatives increased executable size and did not demonstrate a consistent compile-time benefit.

Manual workflow runs can select `benchmark_only` to build and test without publishing a release. Otherwise they publish to the app version's release, or to the tag you enter, replacing its executable.

Rust on this machine was installed to `%USERPROFILE%\.cargo\bin` without changing the system PATH. The staging script adds it for its own session.

## Build and share

To build only the portable executable:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/package-desktop.ps1 -Portable
```

This creates `release/RBX-Tools.exe` without packaging an installer or publishing to OneDrive. GitHub Actions uses this command and uploads only `RBX-Tools.exe` to its workflow artifact and GitHub Release. New versions still receive an automatic release on their first successful `main` build; ordinary commits upload an artifact without creating another release.

To also build an installer and publish the local build files to OneDrive:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/package-desktop.ps1
```

This writes three files to `release/`: `RBX-Tools.exe`, `RBX Tools_<version>_x64-setup.exe` and `latest.json`, which names the version and installer. It then runs `scripts/copy-builds-to-onedrive.ps1`, which copies them to the shared folder, if this computer has it. The version comes from `[workspace.package]` in `Cargo.toml`.

The installer is `crates/desktop/installer.nsi`. It installs for the current user, without administrator rights, into `%LOCALAPPDATA%\RBX Tools`, and upgrades a copy installed by the earlier Tauri installer in place: same folder, Start menu shortcut and uninstall entry. If the app is running, the installer asks before closing it, and never kills it, so a paused Steam comes back online first. `/S` installs silently. Uninstalling asks whether to delete settings too. The desktop app updates from GitHub regardless of whether it was installed or launched as a portable copy.

## Checks

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets
cargo test-ui
```

`cargo test-ui` opens the UI test view out of sight at three window sizes and measures whether icons and text look centered, by the pixels they draw. It is an alias in `.cargo/config.toml` for `--check-alignment`, and also runs on pull requests and `main`.

The native updater tests cover version and asset selection, corrupt downloads, rollback, and a Windows process test that replaces and restarts a renamed executable. To additionally check the real public GitHub download without installing or launching it:

```powershell
cargo test --release -p rbx-core --lib update::release::tests::live_github_download_verifies_without_installing -- --ignored --nocapture
```

The automated tests check Steam path handling and the offline/online controls against a fake Steam. Do not test by interrupting a user's active game or Steam session.

Opt-in live checks against the running Steam client (build with `cargo build -p rbx-core --example <name>`):

- `steam_offline_smoke <steam.exe> [cycles=3] [offline_s=20]`: cycles Steam offline and online through the production controls.
- `steam_connection_smoke <steam.exe> <events.jsonl> <seconds>`: read-only check of the status helper's timeout.
- `steam_ui_ready_check <steam.exe>`: read-only check of the UI-readiness detector used after a restart.

## Source map

App (`crates/desktop/`, the `rbx-desktop` crate): the window, drawn with GPUI over `rbx-core`. It keeps the data folders of the earlier Tauri versions (`dev.rbxtools.desktop`).

- `app/`: `RbxApp`, the root view. `window` opens it, `navigation` moves between pages and dialogs, `actions` runs what buttons start, `live` polls Steam and updates, `animation` schedules redraws, `screenshot` renders scenes to PNGs and `alignment` measures them (`--features screenshot`).
- `model/`: state without drawing, with most of the tests: `state`, `running`, `status`, `views`, `loadshare/` and the UI test view's `testview/`.
- `design/`: the design system's values: `theme` (colors, type), `arrange` (layout shorthands), `layout` (responsive sizes), `icons`, `assets`.
- `paint/`: what GPUI's styles cannot draw: gradients, inset shadows (`panel`), crisp pixel glyphs and bitmaps, and `paragraph`, which wraps text as CSS does.
- `ui/`: everything on screen. `widgets/` (button, card, heading, status icon, text field, tooltip), `shell/` (sidebar, landscape, page scrollbar), `pages/`, `overlays/` (dialogs, toasts, test panel), and the shared `focus`, `hover`, `scroll`, `motion` and `mark` (names for the alignment tests). `tools` lists the add-ons once for the sidebar, library and headings.
- `platform/`: Win32: file dialog, data folders, single instance, window state.

Backend (`crates/core/`, the `rbx-core` crate, free of any UI toolkit). Both crates share one version (`[workspace.package]` in `Cargo.toml`). Every operation fails with one `Error` type (`error.rs`): a kind the interface reacts to, plus a message for the user.

- `app/`: `AppService` (status, network pause, restart, update) over the `SteamControl` trait, with `LocalSteam` as the real Steam; and `PreferencesStore`.
- `addons/loadshare/`: `LoadShareService`. `network/` finds and connects computers, `transfer/` shares and downloads files, `protocol` holds their messages, `group` and `code` the group and its code.
- `steam/`: `SteamExecutable` (a validated `steam.exe`), `SteamInstallation` (finding Steam), `WindowsPath`, `SteamProcesses`, `SteamUi` (window readiness), `SteamRestarter` with an unelevated Explorer launcher, `OfflineSwitch` over Steam's `DevTools` endpoint, and `LoginChecker` with its isolated `LoginHelper` process. Only the diagnostics examples reach it from outside, through `rbx_core::diagnostics` (`crates/core/examples/`).
- `update/`: `check`, `GitHubReleases`, `ExpectedFile` verification, `Installer`, the `StagingFolder` handoff, `UpdateHelper`, and the post-update `complete_startup`.
- `win32.rs`, `busy_flag.rs`, `poll.rs`, `json_file.rs`, `timings.rs`: shared Win32 wrappers, the "already running" guard, waiting with a deadline, settings files, and the timing log.

Everything else:

- `assets/`: images, `art/` (sources of the hand-drawn icons) and `fonts/` ([how they are made](../assets/fonts/README.md)).
- `scripts/package-desktop.ps1` and `crates/desktop/installer.nsi`: the release files.
- `scripts/fonts/` and `scripts/art/`: draw the fonts and the background landscape.
- `scripts/build.ps1`: safe staging build for OneDrive/Documents folders protected by Windows.

Dashboard artwork and fonts are bundled locally. The app has no telemetry.
