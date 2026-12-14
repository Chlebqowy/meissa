# AGENTS.md

Meissa is the terminal (ratatui) sibling of Acrux AI. This repo is **public**: no secrets or
personal data.

* Read `ARCHITECTURE.md` first and keep it accurate.
* The engine lives only in the Acrux repo, pinned by commit in `Cargo.toml`. Don't copy, vendor or
  patch it here. Move the pin with `scripts/sync-acrux.sh`, before a release, and adapt the UI then.
* Keep behaviour, keys and settings in step with Acrux (Acrux's theme and config are shared).
* Keep `cargo build && cargo test && cargo clippy --all-targets` clean.
* Don't release or run `site/publish.sh` without being asked.
* Commit and push once per feature, with yourself as co-author (`(AI)` in the message if you can't).
* Versions restarted at `1.0.0-pre`. Keep the `-pre` suffix until the owner says otherwise.
