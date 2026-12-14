# Meissa

> [!WARNING]
> **Meissa is vibe-coded:** written by AI coding agents. Not every line has been read by a person.

A light terminal home for coding agents: Antigravity, Claude Code, Codex, Kimi and local LLMs.
Meissa is Acrux AI's terminal sibling: the same engine, one session, no tabs, in a ratatui TUI.
It is named after λ Orionis, the head of Orion: a star smaller and dimmer than Acrux, inside a
ring of dust.

**Not released yet:** there are no downloads or packages. Run it from source (the first build
fetches Acrux's engine from GitHub):

```sh
cargo run                                # in the current folder
cargo run -- --backend claude --cwd ~/code/app
cargo run -- -c                          # continue the latest session
```

Its siblings: [Acrux AI](https://chlebqowy.github.io/acrux/) on the desktop and
[Orbit](https://chlebqowy.github.io/orbit/) on Android.

Keys: F1 shows them all. Ctrl+P palette, Ctrl+G agent, Ctrl+M model, Ctrl+O mode, Ctrl+E effort,
Ctrl+S sessions, Ctrl+D workspace, Ctrl+B / Ctrl+I sidebar and inspector, Tab moves focus,
Ctrl+, settings, Ctrl+U agent setup, Ctrl+T theme, Ctrl+Y phone link, Esc / Alt+X stop,
Ctrl+Q quit.

`/session 2` goes to the second open session (Inspector > Active sessions), `/session <title or id>`
to any open or saved one, and `/session` lists them.

Settings are shared with Acrux AI (`~/.config/acrux-ai`). The icon is drawn with sixel, kitty or
iTerm2 graphics where the terminal has them (`MEISSA_IMAGES=halfblocks` to turn them off).

MIT licence (the TUI started as Orbit Deck).
