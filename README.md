# Heads-Up Poker — Texas Hold'em for Gizlet OS

A 1 vs 1 Texas Hold'em game against one AI opponent, built with Rust,
[raylib](https://www.raylib.com/) and [rayui](https://github.com/gizlet/rayui)
for [Gizlet OS](https://gizlet.io/) handhelds (including the R36S) and
desktop development.

It is a port of the author's web poker game (Next.js + WebSocket, up to
10 seats) reduced to its essence: **you launch it and you are already
seated**. No name entry, no menus, no lobby. Hands start automatically,
and when either stack drops below the big blind it is topped back up to
1000 automatically (auto-rebuy), so the game never stops.

## The game

- Heads-up No-Limit Hold'em, blinds 10/20, starting stacks 1000.
- You are the button on the first hand; the button alternates.
- Actions: Fold / Check / Call / Raise, with Min / Pot / All-in raise
  presets.
- The AI plays the web version's strategy: Monte Carlo equity against
  a random (range-weighted) opponent hand, pot-odds decisions, value
  raises and the occasional bluff, tuned by how you have played so far.
- Your current hand strength is always shown under your cards. Tens
  are shown as "10", never "T".
- A win-rate badge by your cards shows your equity against a
  random hand on every street. At showdown both seats get a badge
  computed against the actual hands, updating as each card of a
  staged all-in runout lands.
- All-in runouts and showdowns reveal the AI's cards; after a short
  pause the next hand is dealt automatically.
- The table is presented like the web version: hole cards are dealt
  in one at a time, board cards flip over (an all-in runout deals
  them out one by one), chips fly from the betting seat to the pot
  and from the pot to the winner, a growing chip pile shows the pot,
  every action is labelled at the seat (FOLD / CHECK / CALL / RAISE /
  ALL-IN), and the winner's best five cards light up at showdown.
  Short synthesized sound effects (deal, card flip, chips, win) play
  along; Y toggles them on/off.

## Version notes

- **0.1.3** — renamed from "Poker" to "Heads-Up Poker" (the package
  id is unchanged, so existing installs update in place). No gameplay
  changes.
- **0.1.2** — win-rate badges: your equity against a random hand
  on every street while a hand is live, and both seats' equity
  against the actual hands at showdown, tracking each staged
  runout card as it lands.
- **0.1.1** — the web version's presentation: dealing, card-flip
  and chip-flight animations, the pot pile, seat action labels,
  staged all-in runouts, the showdown flip with the winner's best
  five highlighted, and synthesized sound effects (Y toggles mute).
- **0.1.0** — first build: heads-up play against the AI, raise
  presets, auto-rebuy.

## Controls

Input goes through [gizlet-device-input](https://github.com/gizlet/device-input)
(via rayui), so the player's own mapping, the desktop Launchers'
`GIZLET_INPUT_CONFIG` and Gizlet OS's A/B swap (`GIZLET_SWAP_AB`) all
apply. Defaults:

| Control | Keys (default) | Does |
| --- | --- | --- |
| D-pad | Arrows / W A S D | Move focus between actions |
| A | Space / Enter / K | Confirm the focused action |
| B | Backspace / J | Back (close the raise menu) |
| Y | Gamepad Y | Toggle sound on/off (default on) |

The mouse and a gamepad work too.

## Layout and language

The UI is laid out by rayui in logical units (the screen's short side
is 720 units) from the actual window size every frame, so the same
layout fits 640×480, 720×720, 1024×768 and any desktop window. Text is
drawn with Gizlet Sans from `GIZLET_FONT_DIR` when the Runtime provides
it (rayui handles this and falls back to its bundled fonts on desktop).

UI language follows `GIZLET_LANG`: Japanese when it starts with `ja`,
English otherwise. Hand-strength names come in both languages
(ワンペア / One pair, …).

## Packages

Only the Gizlet OS package ships: target `aarch64-unknown-linux-gnu`,
tier `lite`, entry `bin/poker`. There is **no web package**: this is a
native raylib app built on rayui's desktop/Gizlet OS frame loop, and a
browser build is not part of v1 (the gizlet.io player package is a
possible later addition). No Windows/macOS packages either; desktop
builds are for development (`./scripts/dev.sh run`).

Nothing is persisted in v1 (no saves), so `GIZLET_SAVE_DIR` is not used
yet.

## Development

Needs a stable Rust toolchain (rustup) and, for desktop builds, the
X11/GL development packages raylib wants (on Debian/Ubuntu:
`libx11-dev libxrandr-dev libxinerama-dev libxcursor-dev libxi-dev
libgl1-mesa-dev` plus `cmake` and a C compiler).

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Run the desktop build (keyboard/gamepad input) |
| `./scripts/dev.sh build` | Build the desktop executable |
| `./scripts/dev.sh test` | Run the poker-core unit/integration tests (no display needed) |
| `./scripts/dev.sh package` | Build the Gizlet OS `.gzl` into `dist/` (needs zig, the `aarch64-unknown-linux-gnu` target, Python 3.11+, and runtime 1's raylib as `GIZLET_RAYLIB_LIB`; on this repo's CI the raylib is built from gizlet/os with bazel — see `.github/workflows/store-ci.yml`) |

## Layout of the repo

- `poker-core/` — the game itself as a library: cards, the hand
  evaluator, Monte Carlo equity, the AI, and the heads-up state
  machine. No raylib dependency; fully tested on desktop.
- `app/` — the raylib + rayui front end (binary `poker`): the felt
  table, cards, action buttons, AI pacing, the table animations and
  the sound effects (the WAVs in `app/assets/` are synthesized by
  `scripts/make_sfx.py`, embedded in the binary, and played through
  raylib's audio device; if no audio device opens, the game just
  runs silently).
- `scripts/` — `dev.sh` plus the Gizlet OS packaging integration
  (`package.sh`, `pack.py`, `zig-cc`), adapted from the gizlet-dev
  skill's launcher sample (MIT), and `make_sfx.py`.
- `gizlet.toml` — Store/device metadata (id
  `io.gizlet.cyrus07424.poker`).
- `store/` — the Store listing: `icon.png` (512×512, drawn with
  Python/PIL), `cover.png` (1920×1080 key art, generated by
  `store/make_cover.py`), five real 1024×768 screenshots of the
  desktop build, and the about pages (`about.md`, `about.ja.md`,
  `about.zh-CN.md`). See `ASSETS.md` for provenance.

The poker logic is a Rust port of the TypeScript server of the web
version (`cards.ts`, `evaluator.ts`, `bot.ts`, `engine.ts`), with its
test suites ported and adapted to heads-up play.

## License

MIT, © 2026 cyrus07424. See [LICENSE](LICENSE). rayui and
gizlet-device-input are MIT (gizlet); raylib is zlib/libpng.
