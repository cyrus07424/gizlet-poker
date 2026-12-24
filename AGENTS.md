# Poker

Heads-up Texas Hold'em for Gizlet OS: Rust + raylib + rayui, with the game logic in the `poker-core` library crate. Setup, controls, and key files are in [README.md](README.md).

## Commands

Run these from the repository root. `./scripts/dev.sh test` must pass before each commit. Also run `./scripts/dev.sh package` after changing the build, packaging, assets, or `gizlet.toml`.

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Runs the desktop build with keyboard/gamepad input |
| `./scripts/dev.sh build` | Builds the desktop executable (`app`, binary `poker`) |
| `./scripts/dev.sh test` | Runs the poker-core tests (evaluator, equity/bot, heads-up game flow); no raylib or display needed |
| `./scripts/dev.sh package` | Writes the `.gzl` packages declared in `gizlet.toml` to `dist/` |

## Gizlet rules

- `gizlet.toml` describes the app for the Store and devices, as the [format specification](https://github.com/gizlet/gizlet/blob/main/docs/gizlet-toml.md) defines. Keep `id`, the package targets, and the save layout compatible with released versions.
- Keep `version` plain, without a `-` or `+` suffix. Follow the project's [publishing route](https://github.com/gizlet/skill/blob/main/skills/gizlet-dev/references/release.md). Confirm the intended release and channel before publishing.
- Design for the handheld's D-pad, A, and B on every screen, with keyboard equivalents on desktop. Lay out from the screen's actual size, never a fixed resolution: rayui lays out in logical units (short side 720), so check at least 640×480, 1024×768, a non-4:3 screen such as 720×720, and a resized desktop window. Confirm and back follow the Launcher's A/B setting in `GIZLET_SWAP_AB` (rayui/device-input handle this; never read raw keys yourself).
- Read the keyboard and controllers through gizlet/device-input (via rayui), which applies the player's mapping everywhere. Do not add a key table of the app's own, and do not read keys in the browser build.
- There is no web package in v1 (native raylib app; see README) and nothing is persisted yet. When persistence is added, keep personal state under `GIZLET_SAVE_DIR`. Choose localized text from `GIZLET_LANG`.
- Keep game rules in `poker-core` and UI in `app`. poker-core must never depend on raylib, so its tests keep running anywhere.
- Tens are displayed as "10", never "T" (use `poker_core::cards::display_rank`).
- Ship only code and assets the project may redistribute. Record each third-party asset in `ASSETS.md` and keep the license notices of copied code (the packaging scripts under `scripts/` are adapted from the gizlet-dev skill's launcher sample, MIT).
- Keep `README.md` and this file current when commands, controls, structure, or rules change.

Started with [gizlet/skill](https://github.com/gizlet/skill). Use its migration guide to adopt newer conventions.
