# Meissa

> [!WARNING]
> **Meissa is vibe-coded:** written by AI coding agents. Not every line has been read by a person.

A light terminal home for coding agents: Antigravity, Claude Code, Codex, Kimi and local LLMs.
Meissa is the terminal sibling of [Acrux AI](https://chlebqowy.github.io/acrux/), on the same
engine. It is named after λ Orionis, the head of Orion: a star smaller and dimmer than Acrux,
inside a ring of dust.

![Meissa with the sidebar, a conversation and the inspector](site/img/populated.png)

* **One screen, several sessions.** There are no tabs. A session that is working, waiting for you
  or holding a draft stays open in the background when you switch.
* **Every agent in one place.** Change the agent, model, mode and effort from the keyboard.
* **See what the agent does.** The inspector shows its steps, tool calls with diffs, subagents,
  tokens, cost and usage limits.
* **Your phone as a remote.** Pair with [Orbit](https://chlebqowy.github.io/orbit/) on Android by
  QR code.

## Install

**1.0.0-pre is a prerelease.** Download the file for your system from
[GitHub Releases](https://github.com/Chlebqowy/meissa/releases). All of them come for x86-64 and
ARM64.

| System | Download and install |
|---|---|
| Windows 10/11 | Run the `-setup.exe`: it adds a Start menu shortcut and the `meissa` command. Or use the standalone `.exe`. |
| macOS | Open the `.pkg`. It installs `Meissa.app`, which opens in Terminal, and the `meissa` command. |
| Ubuntu / Debian | `sudo apt install ./meissa_*.deb` (Ubuntu 22.04 or newer) |
| Fedora | `sudo dnf install ./meissa-*.fedora.*.rpm` |
| openSUSE | `sudo zypper install --allow-unsigned-rpm ./meissa-*.opensuse.*.rpm` |
| Other Linux | Make the `.AppImage` executable and run it. Add `--appimage-extract-and-run` if FUSE is missing. |

The packages are unsigned, so Windows SmartScreen or macOS Gatekeeper may warn you.

**Coming from a 4.x beta?** Package managers see 1.0.0-pre as older, so it isn't offered as an
update. Switch once with `sudo apt install --allow-downgrades ./meissa_*.deb`,
`sudo dnf downgrade ./meissa-*.fedora.*.rpm` or
`sudo zypper install --oldpackage --allow-unsigned-rpm ./meissa-*.opensuse.*.rpm`.
On Windows, first uninstall the old combined **Acrux AI and Meissa** (listed as **Acrux AI** if you
have updated Acrux since), or `meissa` keeps starting the old copy. Then run this setup, and
[Acrux AI's](https://github.com/Chlebqowy/acrux/releases) if you use it.

### From source

Needs Rust 1.95 or newer. The first build fetches Acrux's engine from GitHub.

```sh
cargo install --locked --git https://github.com/Chlebqowy/meissa
```

## Use

```sh
meissa                                   # in the current folder
meissa --backend claude --cwd ~/code/app
meissa -c                                # continue the latest session
```

Meissa runs the agents' own command-line tools, so you need at least one of them, or Ollama for
local models. `Ctrl+U` installs an agent or signs you in.

| Key | Does |
|---|---|
| `F1` | show every key |
| `Ctrl+P` | command palette |
| `Ctrl+G` `Ctrl+M` `Ctrl+O` `Ctrl+E` | agent, model, mode, effort |
| `Ctrl+N` `Ctrl+S` | new session, saved sessions |
| `Alt+[` `Alt+]` | previous, next open session |
| `Ctrl+D` | workspace |
| `Ctrl+B` `Ctrl+I` | sidebar, inspector |
| `Ctrl+Y` | link a phone or another computer |
| `Ctrl+,` | settings |
| `Esc` | stop the turn |
| `Ctrl+Q` | quit |

Type `/` for every command. `/session 2` goes to the second open session (Inspector > Active
sessions), `/session <title or id>` to any open or saved one, and `/session` lists the saved ones.

## Configure

Settings are in `meissa.toml` (`~/.config/acrux-ai/` on Linux; Settings shows the path). `/config-help` lists every option,
`meissa --dump-config` prints the file with comments, and `/reload-config` applies your edits. The
theme and agent settings are shared with Acrux AI if you use both.

The icon is drawn with sixel, kitty or iTerm2 graphics where the terminal has them
(`MEISSA_IMAGES=halfblocks` turns them off).

## Develop

[ARCHITECTURE.md](ARCHITECTURE.md) explains the code. The engine lives in
[Chlebqowy/acrux](https://github.com/Chlebqowy/acrux) and is pinned to one commit here.

MIT licence (the TUI started as Orbit Deck). Third-party licences are in
[THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt).
