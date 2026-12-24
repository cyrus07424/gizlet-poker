# Assets

Everything visual and audible in this project is original and drawn
or synthesized in code — there are no third-party art or audio
assets.

| Asset | Source | License |
| --- | --- | --- |
| `store/icon.png` | Drawn with Python/PIL (project script, drawn for 0.1.0) | MIT (this project) |
| `store/cover.png` | `store/make_cover.py` (Python/PIL, DejaVu Sans for the title type) | MIT (this project); DejaVu fonts are public-domain-like (Bitstream Vera license) |
| `store/screenshot-*.png` | Real captures of the desktop build at 1024×768 under Xvfb, scripted with `RAYUI_SCRIPT` and `POKER_SEED` | MIT (this project) |
| `app/assets/*.wav` | Synthesized by `scripts/make_sfx.py` (fixed seed, Python stdlib) | MIT (this project) |
| Card faces / table | Drawn at runtime by the app (raylib shapes + Gizlet Sans / bundled fonts via rayui) | — |

Code notes: the packaging scripts under `scripts/` are adapted from
the gizlet-dev skill's launcher sample (MIT, gizlet). rayui and
gizlet-device-input are MIT (gizlet); raylib is zlib/libpng.
