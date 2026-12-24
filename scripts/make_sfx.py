#!/usr/bin/env python3
"""Generate the app's sound effects into app/assets/ as tiny WAVs.

    python3 scripts/make_sfx.py

The sounds are synthesized here (stdlib only, fixed seed, so the
output is reproducible) and committed to the repo; the app embeds
them with include_bytes! and plays them through raylib's audio
device. No third-party audio is used.

- deal.wav: a soft tick when cards are dealt (a new hand, a street).
- flip.wav: a short filtered-noise swish for a card flipping over
  (board cards, the showdown reveal, each runout card).
- chip.wav: a little stack of clicks for chips moving (bets, calls,
  raises, blinds, the pot flying to the winner).
- win.wav: a two-note chime for the result banner when the player
  wins (or splits) the pot.
"""

import math
import random
import struct
import wave
from pathlib import Path

RATE = 22050
OUT = Path(__file__).resolve().parent.parent / "app" / "assets"


def write_wav(name: str, samples: list[float]) -> None:
    frames = b"".join(
        struct.pack("<h", max(-32767, min(32767, int(s * 32767))))
        for s in samples
    )
    with wave.open(str(OUT / name), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(frames)


def envelope(i: int, n: int, attack: float = 0.004) -> float:
    """Quick attack, exponential decay to zero at the end."""
    t = i / RATE
    a = min(1.0, t / attack)
    return a * math.exp(-4.0 * i / max(1, n))


def deal() -> list[float]:
    n = int(RATE * 0.09)
    return [
        0.45 * envelope(i, n)
        * (math.sin(2 * math.pi * 660 * i / RATE)
           + 0.25 * math.sin(2 * math.pi * 1320 * i / RATE))
        for i in range(n)
    ]


def flip() -> list[float]:
    rng = random.Random(42)
    n = int(RATE * 0.16)
    out = []
    low = 0.0
    slow = 0.0
    for i in range(n):
        # Band-passed noise whose centre sweeps up: a paper swish.
        frac = i / n
        alpha = 0.08 + 0.5 * frac
        x = rng.uniform(-1.0, 1.0)
        low += alpha * (x - low)
        slow += 0.02 * (x - slow)
        bump = math.sin(math.pi * frac) ** 2
        out.append(0.85 * bump * (low - slow))
    return out


def chip() -> list[float]:
    n = int(RATE * 0.18)
    out = [0.0] * n
    for start, gain in ((0.0, 0.6), (0.05, 0.5), (0.10, 0.45)):
        s0 = int(RATE * start)
        for i in range(int(RATE * 0.03)):
            t = i / RATE
            ping = math.sin(2 * math.pi * 2200 * t) * math.exp(-t / 0.006)
            out[s0 + i] += gain * 0.7 * ping
    return out


def win() -> list[float]:
    n = int(RATE * 0.45)
    out = [0.0] * n
    for start, freq, dur in ((0.0, 784.0, 0.18), (0.11, 1174.66, 0.32)):
        s0 = int(RATE * start)
        m = int(RATE * dur)
        for i in range(m):
            t = i / RATE
            tone = math.sin(2 * math.pi * freq * t) + 0.3 * math.sin(
                4 * math.pi * freq * t
            )
            out[s0 + i] += 0.4 * tone * math.exp(-3.0 * i / m)
    return out


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for name, gen in (
        ("deal.wav", deal),
        ("flip.wav", flip),
        ("chip.wav", chip),
        ("win.wav", win),
    ):
        samples = gen()
        write_wav(name, samples)
        print(f"{name}: {len(samples)} samples, peak {max(abs(s) for s in samples):.2f}")


if __name__ == "__main__":
    main()
