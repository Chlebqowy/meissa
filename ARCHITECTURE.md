# Meissa — Architecture

**Purpose:** Meissa (λ Orionis: smaller and dimmer than Acrux) is Acrux's terminal sibling: a
lighter ratatui TUI for coding agents (Antigravity, Claude Code, Codex, Kimi, local LLMs). It started
as a copy of Orbit Deck (`~/Projects/agytui`) and runs Acrux's engine (`acrux::orbit`). No tab strip,
with Acrux's multi-session background parking (running turns, approvals, queued prompts, and drafts
stay alive when switching or starting sessions, listed in Inspector → Active sessions); every Deck
navigation (sidebar, inspector, palette, pickers, settings, keys sheet, agent setup) is kept. The
only animation is the composer hairline breathing while the agent works.

## Build, run, test

```sh
cargo run                                 # [-- --backend claude --cwd <dir> [-c | -r <id>] [--theme slate] [--config file.toml]]
cargo run -- --dump-config                # print commented meissa.toml with every available value
cargo build && target/debug/meissa --demo populated --screenshot screenshots/x.png --size 140x44
    [--palette | --picker model | --settings [--settings-tab config] | --keys | --setup | --focus sidebar]
    [--links share|pair|peers|join|rc]     # the Links sheet, with demo peers
    [--markdown assets/sample.md]          # append a reply (markdown checks)
cargo test                                # deliberately tiny (one frame, one size)
cargo clippy --all-targets                # keep clean; in Termux add --features native-activity
cargo run --example icon                  # re-render assets/meissa.png and meissa-<engine>.png (desktop)
bash scripts/sync-acrux.sh                # before a release: newest Acrux, then adapt the UI
bash site/publish.sh                      # deploy site/ (only when releasing)
```

## Acrux's engine

It is not copied here. `Cargo.toml` pins the public `Chlebqowy/acrux` repo to one commit, so
day-to-day changes in Acrux can't break Meissa. Before each release `scripts/sync-acrux.sh` moves
the pin, and the UI is made compatible then. What Meissa uses: `acrux::orbit` (engine),
`acrux::ui` (prefs, commands, chat folds and files, the icon's sky and paint helpers),
`acrux::keymap` and `acrux::sky`. An engine fix Meissa needs is made and pushed in Acrux, then
pinned here; don't patch or vendor it locally.

To try an uncommitted engine change from `~/acrux`, add to `Cargo.toml` (never commit it):

```toml
[patch."https://github.com/Chlebqowy/acrux"]
acrux-ai = { path = "../acrux" }
```

`MEISSA_IMAGES=sixel|kitty|iterm2|halfblocks` overrides the image protocol detection.

## Releases

A `vX.Y.Z` tag must match the version in `Cargo.toml`. `.github/workflows/release.yml` builds on
x86-64 and ARM64, installs and checks every package, then publishes the GitHub release with
`SHA256SUMS.txt` (a `-pre` version as a prerelease). Run it by hand (`workflow_dispatch`) to test
without publishing. The scripts come from Acrux's `packaging/`; Meissa's installer IDs are its own.

* `packaging/linux/build.sh deb|rpm-fedora|rpm-opensuse VERSION BIN_DIR OUT` and `appimage.sh`.
  Package versions use `1.0.0~pre`, so the release sorts after it.
* `packaging/macos/build.sh VERSION BIN_DIR OUT`: an unsigned `.pkg` whose app opens Terminal.
* `packaging/windows/setup.iss`: a per-user Inno Setup installer with a user PATH entry. A running
  Meissa is renamed out of the way, not closed.
* `packaging/licenses/generate.sh` rewrites `THIRD_PARTY_NOTICES.txt`: run it after changing
  dependencies or moving the Acrux pin.
* Up to v4.2.0-b Acrux's packages contained Meissa, so package managers see 1.0.0 as older.

## Directory map

```
src/main.rs        CLI, terminal setup, the event loop (keys, mouse, engine wake-ups, 100 ms tick)
src/app.rs         ★ App: active + parked engine session slots, global UI fields, refresh() / commit()
src/sessions.rs    Multi-session slots (`SessionSlot`), per-session UI state (`SessionLocal`),
                   `ActiveSession` snapshots, status badges, and Inspector section navigation
src/keys.rs        Deck's key handlers on the merged view; engine work becomes `Cmd`s / session `Effect`s
                   (a bare `/` opens the composer's scrolling popup with every command)
src/meissa_config.rs  Meissa's dedicated human-editable `meissa.toml` (`~/.config/acrux-ai/meissa.toml`,
                   `--config`, `--dump-config`, `/reload-config`): only Meissa-applicable settings
                   (no Acrux desktop-only options), inline docs, `CONFIG_SPEC` for Settings > Config,
                   and `[Meissa runtime]` / `MEISSA_CAPABILITIES.md` agent awareness registration
src/mode.rs        Acrux's mode system (Composer, Conversation, Sidebar, Inspector, Settings),
                   derived from state, with `/<name>-mode` commands and the 1-2 line mode + switch guide
src/settings.rs    Acrux's tabbed Settings sheet (General, Look, Conversation, Agents, Sync, Config,
                   About): edits `meissa.toml`, syncs shared `config.toml` / `prefs.toml`, and shows
                   every available `meissa.toml` key & allowed value in Config (`/config-help`)
src/shortcuts.rs   Honours shortcut overrides (`meissa.toml` `[shortcuts]` / `prefs.toml`) in Meissa's
                   key dispatch, mode guide, and F1 Keys sheet
src/links.rs       Links sheet state and keys (Ctrl+Y): sharing + pairing, saved peers, Claude RC
src/theme.rs       Acrux's theme with ratatui colours (a mirror struct + wrapped helpers)
src/icon.rs        the icon on the home screen via ratatui-image (thread-local picker + cache); on Android
                   (where ratatui-image does not build: rustix has no shm) plain half blocks
src/markdown.rs    CommonMark/GFM renderer (pulldown-cmark) + syntect code cards
src/screenshot.rs  TestBackend -> PNG in the terminal font (JetBrainsMono Nerd Font), border audit
src/clipboard.rs   system clipboard through OS tools
src/mode.rs        Acrux's modes (composer, conversation, sidebar, inspector, settings)
src/shortcuts.rs   key bindings on Acrux's keymap types
examples/icon/     the icon generator (headless.rs renders, mark.rs draws the star)
packaging/         installers and packages (see Releases); licenses/ makes the notices
plan/              open work
src/workspace.rs   Workspace picker path input, disk folder suggestions, and Tab completion
src/ui/            Deck's renderers: mod (shell, breakpoints, COLUMN, BUSY), sidebar, stream,
                   turn (skills / subagents / background commands / files modified under each turn), composer,
                   inspector, statusbar, overlays (palette, pickers, setup, keys), settings, links (QR)
assets/meissa.png  the icon (256 px; website, docs); meissa-<engine>.png one per engine, used in the TUI
site/              the Meissa website (static, not deployed)
```

## Data flow

`core::spawn_tab` / `core::spawn_tab_with_model_mode` (Acrux) runs each live session on tokio and
publishes `Arc<AppState>` snapshots, waking Meissa through the shared repaint callback. Displaced
sessions that are working, waiting for approval/question, connecting, sharing remotely, or holding
queued prompts or a composer draft stay parked in `App::parked` (shut down cleanly on exit or via
Inspector `x`/`Delete`), matching Acrux's session parking. Deck's renderers and key handlers expect
one mutable `AppState`, so `App` keeps:

* `local`: Meissa's global UI fields (focus, overlays and their indexes, theme, should_quit), listed
  once in `global_ui_fields!`;
* `SessionLocal` on each `SessionSlot`: per-session UI fields (composer draft, cursor, undo/redo,
  prompt history navigation, stream scroll, tool cursor) preserved across switches;
* `view`: rebuilt by `refresh()` each frame = active snapshot + global + per-session UI fields, plus
  Meissa's toast, a pending config, Acrux-only slash commands removed, the link hue snapped;
* `active_sessions`: live sessions (active + parked) in stable creation order, rendered in Inspector
  → Active sessions, Sidebar live badges, and the Statusbar background pill;
* keys edit `view`; `commit()` copies global and per-session UI fields back and sends a changed
  config as `Cmd::Config` to every live session (and the usage budgets to `Globals::caps`).

`/session <n | title | id>` goes through `sessions::find_session` (open sessions before saved ones,
several saved matches open the filtered picker), then `select_session` / `open_session`.

Engine-raised overlays (`/settings`, `/model`, `/quit`, `/theme`, ...) are adopted on their
rising edge in `adopt()`, then cleared in the engine (`DismissOverlays`, `ClosePicker`).

## Links (same as Acrux)

* Hosting, approval and revocation are engine commands (`ToggleRemote`, `PairDecision`,
  `ForgetDevices`, `Connect`, `/reconnect`). Joining another computer and the peer list logic are
  `acrux::orbit::remote::peers`, shared with Acrux's Settings > Bridges.
* Peers live in Acrux's `prefs.toml`; Meissa rewrites only `peers` (`Prefs::save_peers`) and
  re-reads them when the sheet opens. Devices are Acrux's `remote-devices.json` (hashes only, so
  they are counted, not named). A running Acrux keeps its own copy of prefs and can overwrite a
  peer Meissa added.
* The sheet never opens by itself on a pairing request (a key meant for the composer must not
  let a device in); a toast and the inspector point to Ctrl+Y.
* `/connect orbit://…` is handled by the sheet, so the invitation stays out of prompt history.

## Key decisions

* Its own repo, linking the `acrux` crate at a pinned commit instead of copying the engine. The
  price is that `acrux` (with eframe) is compiled too, and Acrux's fixes arrive only on a sync.
* Meissa has its own human-editable `meissa.toml` (`~/.config/acrux-ai/meissa.toml`, `--config`,
  `--dump-config`) with only Meissa-applicable settings, seeded from and synced with Acrux's
  shared `config.toml` and `prefs.toml` (leaving Acrux desktop-only options untouched).
* Dropped from Deck: tiled panes, the raw protocol log drawer, spinners and the hue transition.
* Tests stay light (one frame at one size): it is developed on a laptop.

## Gotchas

* `ratatui-image` queries the terminal on stdin: `icon::init(true)` must run before the event
  stream starts. Windows ConPTY may not answer; then it falls back to half blocks.
* The terminal font (JetBrainsMono Nerd Font) lacks ✦ ★ ☐ ☑ ∗ ◐ ◑ ⏵ ⏸: stick to glyphs it has
  (◎ ◆ ◇ ◈ ◦ ◌ ▎ ● ✓). Screenshots fall back to Cascadia Mono for missing glyphs.
* Match the engine's enums with a wildcard where a new variant needn't break the UI (e.g.
  `ToolCallKind`).
