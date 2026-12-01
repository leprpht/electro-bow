"""Recorded Q excerpts and the standard layered D chord for offline comparisons."""

from pathlib import Path

import numpy as np
import soundfile as sf

RECORDINGS = Path(__file__).resolve().parents[2] / "ThirdParty/q/test/audio_files"


def excerpt(name, seconds, align=False):
    samples, rate = sf.read(RECORDINGS / (name + ".wav"), dtype="float32")
    start = 0
    if align:
        start = max(
            0, int(np.flatnonzero(np.abs(samples) > 0.025)[0]) - int(0.03 * rate)
        )
    return samples[start : start + int(seconds * rate)].copy(), rate


def strum():
    # An open D voicing assembled from individual recorded strings, with
    # staggered attacks so the swell also encounters already-ringing strings.
    # Use distinct takes for D, A, D and F# (open, 12th, 12th and 24th fret).
    notes = ["3a-D", "2b-A-12th", "3b-D-12th", "-2c-F#-24th"]
    takes = [excerpt(note, 3.0, align=True) for note in notes]
    rate = takes[0][1]
    assert all(sr == rate for _, sr in takes)
    spacing = round(rate * 0.023)
    chord = np.zeros(rate * 3 + spacing * (len(takes) - 1), dtype="float32")
    for i, (take, _) in enumerate(takes):
        start = spacing * i
        chord[start : start + len(take)] += 0.35 * take
    return chord, rate
