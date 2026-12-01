"""Measure the packaged VST3 with the repository's Release validation-host."""

import argparse
import csv
import subprocess
from pathlib import Path

import numpy as np


def measure(host, plugin, rate, channels, block, seconds, mode):
    # Repeating six-second guitar-like workload includes a decay, a bend and a mute.
    t = np.arange(6 * rate) / rate
    env = np.where(t % 2 < 1.65, np.exp(-2 * (t % 2)), 0)
    source = np.stack(
        [
            env
            * (
                0.18 * np.sin(2 * np.pi * (110 + 0.4 * ch) * t)
                + 0.055 * np.sin(2 * np.pi * (197 * t + 1.3 * t * t))
            )
            for ch in range(channels)
        ],
        axis=1,
    ).astype("<f4")
    cmd = [
        host,
        plugin,
        rate,
        channels,
        block,
        50,
        1,
        0.5,
        0.5,
        0.5,
        0.5,
        "measure",
        seconds,
        mode,
    ]
    data = subprocess.run(
        list(map(str, cmd)), input=source.tobytes(), stdout=subprocess.PIPE, check=True
    )
    records = np.frombuffer(data.stdout, dtype=np.uint64).reshape(-1, 6)
    assert np.all(records[:257, 1] == 0) and records[-1, 1] == 0
    rows = records[257:-1]
    wall = rows[:, 2] / 1000  # microseconds
    deadline = rows[:, 1] * (1e6 / rate)
    assert rows[-1, 0] + rows[-1, 1] == records[-1, 0]
    peak = np.max(rows[:, 4].astype(np.uint32).view(np.float32))
    assert np.isfinite(peak) and 0 < peak <= 0.980001
    missed = []
    for i in np.flatnonzero(wall >= deadline):
        missed.append(
            (
                rate,
                channels,
                int(rows[i, 1]),
                int(rows[i, 0]),
                int(rows[i, 0]) % (6 * rate),
                wall[i],
                rows[i, 3] / 1000,
                wall[i - 1] if i else None,
                wall[i + 1] if i + 1 < len(rows) else None,
            )
        )
    return {
        "mode": mode,
        "rate": rate,
        "channels": channels,
        "block": block,
        "seconds": seconds,
        "callbacks": len(wall),
        "frames": records[-1, 0],
        "resets": records[-1, 5],
        "mean_us": np.mean(wall),
        "median_us": np.median(wall),
        "p99_us": np.percentile(wall, 99),
        "p999_us": np.percentile(wall, 99.9),
        "max_us": np.max(wall),
        "peak": peak,
        "mean_load_pct": 100 * np.sum(wall) / np.sum(deadline),
        "raw_misses": np.sum(wall >= deadline),
        "misses_with_thread_over_deadline": np.sum(
            (wall >= deadline) & (rows[:, 3] / 1000 >= deadline)
        ),
    }, missed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("host", "plugin", "csv"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--baseline", action="store_true")
    parser.add_argument(
        "--blocks",
        nargs="+",
        type=int,
        default=[16, 17, 32, 64, 128, 256, 512],
        help="Block sizes for the Direct plugin qualification matrix",
    )
    parser.add_argument(
        "--cell", type=int, nargs=3, metavar=("RATE", "CHANNELS", "FRAMES")
    )
    parser.add_argument("--seconds", default=2, type=int)
    parser.add_argument(
        "--stress",
        type=int,
        help="Run one mixed-partition cell for this many wall seconds",
    )
    args = parser.parse_args()
    if args.stress:
        cells = [(48000, 2, 64, args.stress, "direct-mixed")]
    elif args.cell:
        cells = [(*args.cell, args.seconds, "fixed" if args.baseline else "direct")]
    elif args.baseline:
        cells = [
            (rate, 2, block, args.seconds, "fixed")
            for rate, block in [(48000, 64), (192000, 16), (192000, 17)]
        ]
    else:
        cells = [
            (r, ch, b, args.seconds, "direct")
            for r in (44100, 48000, 96000, 192000)
            for ch in (1, 2)
            for b in args.blocks
        ]
    with (
        args.csv.open("w", newline="") as f,
        args.csv.with_suffix(".misses.csv").open("w", newline="") as trace,
    ):
        misses = csv.writer(trace)
        misses.writerow(
            [
                "rate",
                "channels",
                "actual_frames",
                "tick",
                "stimulus_frame",
                "wall_us",
                "enclosing_thread_us",
                "previous_us",
                "next_us",
            ]
        )
        writer = None
        for cell in cells:
            row, late = measure(args.host, args.plugin.resolve(), *cell)
            misses.writerows(late)
            if writer is None:
                writer = csv.DictWriter(f, fieldnames=row)
                writer.writeheader()
            writer.writerow(row)
            f.flush()


if __name__ == "__main__":
    main()
