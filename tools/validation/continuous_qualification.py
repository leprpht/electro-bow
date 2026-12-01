"""Per-stroke shipped output, component continuity and negative controls."""

import csv
from pathlib import Path

import numpy as np
from continuous_audition import (
    FACTORY,
    FULL,
    RATE,
    SHAPED,
    chord_changes,
    db,
    metrics,
    phrase,
    rms,
)


def write_rows(path, rows):
    with path.open("w", newline="") as file:
        writer = csv.DictWriter(file, fieldnames=rows[0])
        writer.writeheader()
        writer.writerows(rows)


def negative_cases():
    t = np.arange(2 * RATE) / RATE
    phase = 2 * np.pi * 82.41 * t
    for name, p in [
        ("low-E", phase),
        ("steady-sine", 2 * np.pi * 440 * t),
        ("slow-vibrato", phase + 0.22 * np.sin(2 * np.pi * 4 * t)),
        ("fast-vibrato", phase + 0.13 * np.sin(2 * np.pi * 9 * t)),
        (
            "bend",
            phase + 2 * np.pi * 12 * np.cumsum(np.clip((t - 0.4) / 0.3, 0, 1)) / RATE,
        ),
        (
            "slide",
            phase + 2 * np.pi * 250 * np.cumsum(np.clip((t - 0.4) / 0.45, 0, 1)) / RATE,
        ),
    ]:
        yield name, 0.16 * np.sin(p)
    yield (
        "rich",
        0.15 * (np.sin(phase) + 0.35 * np.sin(3 * phase) + 0.15 * np.sin(7 * phase)),
    )
    yield "beating", 0.11 * (np.sin(phase) + np.sin(2 * np.pi * 87.41 * t))
    yield "smooth-level", (0.13 + 0.06 * np.sin(2 * np.pi * 2 * t)) * np.sin(phase)
    yield "hum", 0.003 * np.sin(2 * np.pi * 50 * t)
    yield "noise", np.random.default_rng(42).normal(0, 0.00013, len(t))


def continuity(host):
    rows = []
    for name, hz, ring in [
        ("low-ringing", 660, 82),
        ("high-ringing", 110, 1450),
        ("shared-low", 147, 98),
    ]:
        spacing = 0.25
        x = phrase(hz=hz, ring=ring)
        t = np.arange(len(x)) / RATE
        # Independently solve the known injected lines in each window. Include
        # pick partials and their known decay so leakage does not masquerade
        # as broadband pumping, especially in the short shared-band window.
        phase = 2 * np.pi * t
        age = (np.arange(len(t)) % round(spacing * RATE)) / RATE
        columns = []
        for f, env in [
            (ring, 1),
            (hz, 1),
            *((hz * k, np.exp(-75 * age)) for k in (3, 11, 19)),
        ]:
            columns.extend([env * np.sin(f * phase), env * np.cos(f * phase)])
        basis = np.column_stack(columns)
        for label, p in [("factory", FACTORY), ("full", FULL), ("attack", SHAPED)]:
            y = host.render(x, RATE, p)
            for i in range(1, 7):
                gains = {}
                for part, a, b in [
                    ("before", -0.028, -0.004),
                    ("early", 0.002, 0.020),
                    ("recovery", 0.052, 0.080),
                ]:
                    sl = slice(
                        round((i * spacing + a) * RATE), round((i * spacing + b) * RATE)
                    )
                    amps = np.linalg.lstsq(
                        basis[sl], np.column_stack([x[sl], y[sl]]), rcond=None
                    )[0]
                    ratio = db(
                        np.hypot(amps[::2, 1], amps[1::2, 1])
                        / np.maximum(1e-12, np.hypot(amps[::2, 0], amps[1::2, 0]))
                    )
                    gains[part] = ratio[:2]
                rows.append(
                    {
                        "case": name,
                        "stage": label,
                        "event": i,
                        "ringing_early_change_db": gains["early"][0]
                        - gains["before"][0],
                        "ringing_early_gain_db": gains["early"][0],
                        "fresh_early_gain_db": gains["early"][1],
                        "fresh_recovery_gain_db": gains["recovery"][1],
                        "fresh_rise_db": gains["recovery"][1] - gains["early"][1],
                    }
                )
    return rows


def qualify(old, new, out):
    out.mkdir(exist_ok=True, parents=True)
    strokes = []
    poly = []
    false = []
    for version, host in [("1.7.1", old), ("1.7.2", new)]:
        for spacing in [0.5, 0.25, 0.125, 0.083, 0.0625]:
            x = phrase(spacing)
            for attack in [0, 25, 50, 100, 200, 500]:
                y = host.render(x, RATE, (attack, *FACTORY[1:]))
                for row in metrics(x, y, RATE, spacing):
                    strokes.append(
                        dict(version=version, spacing=spacing, attack=attack, **row)
                    )
        for row in continuity(host):
            poly.append(dict(version=version, **row))
        for name, x in negative_cases():
            x = x.astype("f4")
            y = host.render(x, RATE, SHAPED)
            # Windowed output vs input gain after initial swell, with a finite
            # denominator even at deep two-tone cancellation points.
            a = x[RATE // 3 :]
            b = y[RATE // 3 :]
            n = RATE // 100
            a = a[: len(a) // n * n].reshape(-1, n)
            b = b[: a.size].reshape(a.shape)
            gains = db(np.sqrt((b * b).sum(axis=1) / (a * a).sum(axis=1)))
            false.append(
                {
                    "version": version,
                    "case": name,
                    "min_gain_db": min(gains),
                    "max_gain_db": max(gains),
                    "rms_error_over_input": rms(b - a) / rms(a),
                }
            )
    for row in false:
        if row["version"] == "1.7.2":
            limit = {"beating": 1.1, "noise": 0.4, "slide": 0.1}.get(row["case"], 0.03)
            assert -limit < row["min_gain_db"] <= row["max_gain_db"] < limit, row
    for row in poly:
        if row["version"] == "1.7.2" and row["stage"] == "factory":
            assert (
                row["ringing_early_change_db"] > -3.1 and row["fresh_rise_db"] > 0.3
            ), row
    # Compare the known components of every established voicing, including
    # repeat strums and the transition between different overlapping chords.
    chords = []
    x, fs = chord_changes()
    for version, host in [("1.7.1", old), ("1.7.2", new)]:
        y = host.render(x, fs, FULL)
        for event, notes in enumerate(
            [
                (110, 165, 220),
                (110, 165, 220),
                (98, 147, 196),
                (98, 147, 196),
                (130.81, 164.81, 196),
            ]
        ):
            sl = slice(
                round((0.25 * event + 0.07) * fs), round((0.25 * event + 0.20) * fs)
            )
            t = np.arange(sl.stop - sl.start) / fs
            window = np.hanning(len(t))
            for hz in notes:
                ref = window * np.exp(-2j * np.pi * hz * t)
                gain = float(db(abs(np.sum(ref * y[sl]) / np.sum(ref * x[sl]))))
                assert -6 < gain < 6, (version, event, hz, gain)
                chords.append(
                    {"version": version, "strum": event, "hz": hz, "gain_db": gain}
                )
    write_rows(out / "chords.csv", chords)
    write_rows(out / "strokes.csv", strokes)
    write_rows(out / "continuity.csv", poly)
    write_rows(out / "negative.csv", false)


if __name__ == "__main__":
    import argparse

    from direct_audition import Host

    p = argparse.ArgumentParser(description=__doc__)
    for name in ["host", "baseline", "plugin", "out"]:
        p.add_argument(name, type=Path)
    a = p.parse_args()
    qualify(Host(a.host, a.baseline), Host(a.host, a.plugin), a.out)
