"""Continuous Bow comparisons using packaged VST3 audio and offline stage captures."""

import argparse
import hashlib
import json
import shutil
import subprocess
import zipfile
from pathlib import Path

import numpy as np
import soundfile as sf
from direct_audition import (
    FIXTURES,
    FULL,
    Q_AUDIO,
    SHAPED,
    Host,
    cases,
    db,
    diagnostics,
    hash_file,
    packaged_boundaries,
    plt,
    rms,
)

FACTORY = (50, 0.5, 0.5, 0.5, 0.5, 0.5)
RATE = 48000


def phrase(spacing=0.25, levels=(1.0,) * 7, hz=220.0, ring=0.0, level=0.18):
    """Continuous carrier with replenished amplitude and a decaying pick spectrum."""
    n = round(spacing * RATE)
    t = np.arange(n * len(levels)) / RATE
    age = (np.arange(len(t)) % n) / RATE
    phase = 2 * np.pi * hz * t
    weights = np.repeat(levels, n)
    carrier = (0.50 + 0.5 * weights * np.exp(-5 * age)) * np.sin(phase)
    pick = (
        weights
        * np.exp(-75 * age)
        * (
            0.50 * np.sin(3 * phase)
            + 0.38 * np.sin(11 * phase)
            + 0.20 * np.sin(19 * phase)
        )
    )
    return (level * (carrier + pick) + 0.12 * np.sin(2 * np.pi * ring * t)).astype("f4")


def trace(binary, x, rate, controls, y):
    raw = subprocess.run(
        list(map(str, [binary, rate, *controls])),
        input=x.astype("<f4").tobytes(),
        stdout=subprocess.PIPE,
        check=True,
    )
    frames = np.frombuffer(raw.stdout, dtype="<f8").reshape(len(x), 30)
    np.testing.assert_allclose(frames[:, -1], y, rtol=0, atol=3e-7)
    return frames


def metrics(x, y, fs, spacing):
    """Gain windows exclude first 2 ms of causal evidence collection."""
    rows = []
    n = round(fs * spacing)
    for i in range(len(x) // n):
        a, b = x[i * n : (i + 1) * n], y[i * n : (i + 1) * n]
        width = round(0.008 * fs)
        early = slice(round(0.002 * fs), round(0.012 * fs))
        late = slice(
            round(min(0.052, spacing * 0.68) * fs),
            round(min(0.080, spacing * 0.94) * fs),
        )

        def gain(s, output=b, source=a):
            return float(db(rms(output[s]) / rms(source[s])))

        e, l = gain(early), gain(late)
        # Earliest trailing window reaching 90% of the measured dB rise.
        crossings = [
            j
            for j in range(early.stop, late.stop + 1, round(0.001 * fs))
            if gain(slice(j - width, j)) >= e + 0.9 * (l - e)
        ]
        rows.append(
            {
                "event": i,
                "early_db": e,
                "late_db": l,
                "rise_db": l - e,
                "recovery_ms": 1000 * crossings[0] / fs
                if crossings and l > e
                else None,
                "peak_gain_db": float(
                    db(max(abs(b[: early.stop])) / max(abs(a[: early.stop])))
                ),
            }
        )
    return rows


def capture(host, binary, out, name, x, fs, spacing=None):
    out.mkdir(parents=True, exist_ok=True)
    signals = {"DI": x}
    for label, p in [
        ("factory", FACTORY),
        ("full", FULL),
        ("attack", SHAPED),
        ("no-sat", (50, 0.5, 0.5, 0, 0.5, 0.5)),
        ("no-noise", (50, 0.5, 0, 0.5, 0.5, 0.5)),
    ]:
        signals[label] = host.render(x, fs, p)
    f = trace(binary, x, fs, FACTORY, signals["factory"])
    bands = f[:, :24].reshape(-1, 4, 6)
    supported = bands[:, :, 5].sum(axis=1)
    signals["attack-sustain"] = supported
    signals["post-rounding"] = f[:, 24:28].sum(axis=1)
    for label, signal in signals.items():
        sf.write(out / f"{label}.wav", signal, fs, subtype="FLOAT")
    rounding_delta = signals["post-rounding"] - supported
    limiter_reduction = np.maximum(
        0.0, db((abs(f[:, -2]) + 1e-12) / (abs(f[:, -1]) + 1e-12))
    )
    stats = {
        "case": name,
        "rate": fs,
        "trace_package_max_error": float(max(abs(f[:, -1] - signals["factory"]))),
        "sustain_gain_max": float(bands[:, :, 4].max()),
        "rounding_delta_rms_over_supported": rms(rounding_delta) / rms(supported),
        "factory_noise_delta_rms_over_output": rms(
            signals["no-noise"] - signals["factory"]
        )
        / rms(signals["factory"]),
        "factory_sat_delta_rms_over_output": rms(signals["no-sat"] - signals["factory"])
        / rms(signals["factory"]),
        "protection_peak_reduction_db": float(limiter_reduction.max()),
    }
    if spacing:
        stats["events"] = []
        for label in sorted(signals.keys() - {"DI"}):
            for row in metrics(x, signals[label], fs, spacing):
                start = row["event"] * round(fs * spacing)
                end = start + round(fs * spacing)
                row.update(
                    stage=label,
                    factory_saturation_delta_rms=rms(rounding_delta[start:end]),
                    factory_protection_peak_reduction_db=float(
                        limiter_reduction[start:end].max()
                    ),
                )
                stats["events"].append(row)
    # Average control signals and waveform RMS over 1 ms for compact plots.
    n = max(1, round(fs * 0.001))

    def buckets(a):
        return a[: len(a) // n * n].reshape(-1, n, *a.shape[1:])

    data = {
        "t": (np.arange(len(f) // n) + 0.5) * n / fs,
        "input_rms": np.sqrt((buckets(x) ** 2).mean(axis=1)),
        "output_rms": np.sqrt((buckets(f[:, -1]) ** 2).mean(axis=1)),
    }
    for b in range(4):
        for k, label in enumerate(["input", "level", "novelty", "gain", "sustain"]):
            data[f"{label}_{b}"] = buckets(bands[:, b, k]).mean(axis=1)
    np.savez_compressed(out / "trace.npz", **data)
    fig, axes = plt.subplots(5, 1, figsize=(10, 8), sharex=True, layout="constrained")
    for label in ["input_rms", "output_rms"]:
        axes[0].plot(data["t"], db(data[label]), label=label)
    axes[0].set(ylabel="RMS dBFS", ylim=(-75, 0), title=name)
    axes[0].legend()
    for ax, k in zip(axes[1:], ["level", "novelty", "gain", "sustain"]):
        for b in range(4):
            ax.plot(data["t"], data[f"{k}_{b}"], label=str(b + 1))
        ax.set_ylabel(k)
    axes[-1].set_xlabel("Time (s)")
    axes[1].legend(ncol=4)
    fig.savefig(out / "trace.png", dpi=120)
    plt.close(fig)
    (out / "analysis.json").write_text(
        json.dumps(stats, indent=2, allow_nan=False) + "\n"
    )
    return stats


def stage_study(host, binary, out):
    for name, x, rate, spacing in study_cases():
        capture(host, binary, out / name, name, x, rate, spacing)

    for name, x, fs, _ in edited_cases():
        capture(host, binary, out / name, name, x[: 7 * (fs // 4)], fs, 0.25)
    # A two-tone decay isolates the nonlinear difference at actual operating
    # levels. Analyze just the steady window in which makeup is established.
    t = np.arange(2 * RATE) / RATE
    x = (
        0.32
        * np.exp(-2.6 * t)
        * (np.sin(2 * np.pi * 187 * t) + np.sin(2 * np.pi * 233 * t))
    ).astype("f4")
    p = (50, 1, 0, 1, 0.5, 0.5)
    y = host.render(x, RATE, p)
    f = trace(binary, x, RATE, p, y)
    bands = f[:, :24].reshape(-1, 4, 6)
    supported = bands[:, :, 5].sum(axis=1)
    rounded = f[:, 24:28].sum(axis=1)
    segment = slice(round(0.55 * RATE), round(0.95 * RATE))
    window = np.hanning(len(t[segment]))

    def amp(signal, hz):
        return abs(
            np.sum(signal[segment] * window * np.exp(-2j * np.pi * hz * t[segment]))
        )

    products = {}
    for name, signal in [
        ("DI", x),
        ("supported", supported),
        ("rounded", rounded),
        ("output", y),
    ]:
        products[name] = {
            str(hz): float(db(amp(signal, hz) / amp(signal, 187)))
            for hz in [141, 279, 561]
        }
    products["nonlinear_difference_rms_over_supported"] = rms(
        (rounded - supported)[segment]
    ) / rms(supported[segment])
    (out / "decay-products.json").write_text(json.dumps(products, indent=2) + "\n")


def study_cases():
    for name, levels in [
        ("equal", (1.0,) * 7),
        ("quieter", np.linspace(1, 0.35, 7)),
        ("louder", np.linspace(0.35, 1, 7)),
    ]:
        yield name, phrase(levels=levels), RATE, 0.25
    for name in ["GLines1", "Hammer-Pull High E"]:
        x, fs = sf.read(Q_AUDIO / (name + ".wav"), dtype="float32")
        yield name, x[: fs * 4], fs, None


def edited_repicks(source, threshold, retained):
    x, fs = sf.read(FIXTURES / (source + ".wav"), dtype="float32")
    onset = np.flatnonzero(abs(x) > threshold * max(abs(x)))[0]
    take = x[onset:].copy()
    take[-fs // 25 :] *= np.linspace(1, 0, fs // 25)
    spacing = fs // 4
    y = np.zeros(6 * spacing + len(take), dtype="f4")
    for i, weight in enumerate(np.linspace(0.8, 0.35, 7)):
        ringing = y[i * spacing :]
        ringing *= retained + (1.0 - retained) * np.exp(
            -np.arange(len(ringing)) / (0.009 * fs)
        )
        ringing[: len(take)] += weight * take
    return y, fs


def edited_cases():
    for name, source, threshold, retained in [
        ("edited-overlapping-low-E", "fsbs-E2_s1_01", 0.015, 1.0),
        ("edited-TECHS-P1-204", "techs-P1-204", 0.10, 0.55),
        ("edited-TECHS-P1-60", "techs-P1-60", 0.10, 0.55),
        ("edited-TECHS-P2-204", "techs-P2-204", 0.10, 0.55),
    ]:
        x, fs = edited_repicks(source, threshold, retained)
        yield (
            name,
            x,
            fs,
            (
                f"Edited {source}.wav trimmed at {threshold:.1%} peak. Seven overlapping "
                f"copies at 250 ms, gains .8 to .35. Each pick leaves {retained:.0%} of previous "
                "ringing after a 9 ms time constant. Each take ends with a 40 ms fade."
            ),
        )


def chord_changes():
    fs = RATE
    spacing = 0.25
    voicings = [
        (110, 165, 220),
        (110, 165, 220),
        (98, 147, 196),
        (98, 147, 196),
        (130.81, 164.81, 196),
    ]
    t = np.arange(round((len(voicings) * spacing + 0.4) * fs)) / fs
    x = np.zeros_like(t)
    for i, chord in enumerate(voicings):
        for j, hz in enumerate(chord):
            age = np.maximum(0, t - i * spacing - j * 0.012)
            phase = 2 * np.pi * hz * age
            x += (
                0.06
                * np.exp(-4.5 * age)
                * (
                    np.sin(phase)
                    + 0.44 * np.sin(3 * phase)
                    + 0.35 * np.exp(-80 * age) * np.sin(17 * phase)
                )
            )
    return x.astype("f4"), fs


def listening_cases():
    for name in ["GLines1", "GLines2", "riff_0_0"]:
        source = Q_AUDIO / (name + ".wav")
        x, fs = sf.read(source, dtype="float32")
        yield (
            name,
            x[: 6 * fs],
            fs,
            str(source) + " (first six seconds or end of performance)",
        )
    yield from edited_cases()
    x, fs = chord_changes()
    yield (
        "synthetic-changing-strums",
        x,
        fs,
        "Five synthetic three-string strums, 12 ms string spacing with overlapping decays",
    )
    for name, x, rate, spacing in study_cases():
        if spacing:
            yield (
                name,
                x,
                rate,
                "Synthetic continuous 220 Hz carrier with replenished pick partials",
            )
    yield from cases()


def comparison(old, new, out):
    out.mkdir(parents=True, exist_ok=True)
    for line in (FIXTURES / "SHA256SUMS").read_text().splitlines():
        sha, path = line.split("  ", 1)
        assert hash_file(Path(path)) == sha, path
    for name in ["SHA256SUMS", "ATTRIBUTION.md"]:
        shutil.copy(FIXTURES / name, out / name)
    shutil.copy(Q_AUDIO.parents[1] / "LICENSE", out / "Q-LICENSE")
    guide = """Compare the two factory-matched files on GLines1 and riff_0_0 first.
Listen for the next pick rising while the preceding string continues ringing.
Then compare edited-overlapping-low-E, synthetic-changing-strums, the recorded bend,
palm mute and vibrato in the full listening directory. Compare half and full Character, attack alone and no saturation.
Files without 'matched' retain the actual gain. Playback matching uses one constant
per whole phrase. The Vaisvil bow strokes are separate reference performances.
The Q recordings and their derivatives are for local evaluation. See ATTRIBUTION.md,
Q-LICENSE and measurements.json for sources, edits, matching gains and file hashes.
"""
    (out / "LISTENING.txt").write_text(guide)
    report = {
        "packages": {
            v: hash_file(h.plugin / "Contents/MacOS/ElectroBow")
            for v, h in [("1.7.1", old), ("1.7.2", new)]
        },
        "distortion": {v: diagnostics(h) for v, h in [("1.7.1", old), ("1.7.2", new)]},
        "boundaries": packaged_boundaries(new),
        "cases": {},
    }
    for name, x, fs, source in listening_cases():
        folder = out / name
        folder.mkdir(exist_ok=True)
        if name.startswith("vaisvil"):
            versions = {"bowed-reference": x}
        else:
            x = np.pad(x, (0, round(0.30 * fs)))
            versions = {"DI": x}
            for v, h in [("1.7.1", old), ("1.7.2", new)]:
                for label, p in [
                    ("factory", FACTORY),
                    ("full", FULL),
                    ("attack", SHAPED),
                ]:
                    versions[v + "-" + label] = h.render(x, fs, p)
            versions["1.7.2-no-saturation"] = new.render(
                x, fs, (50, 0.5, 0.5, 0, 0.5, 0.5)
            )
        levels = {label: rms(y) for label, y in versions.items()}
        target = min(
            0.08,
            *(0.89 * levels[label] / np.max(abs(y)) for label, y in versions.items()),
        )
        row = {
            "source": source,
            "input_float32_sha256": hashlib.sha256(
                x.astype("<f4").tobytes()
            ).hexdigest(),
            "rate": fs,
            "matching_gain": {},
        }
        for label, y in versions.items():
            gain = target / levels[label]
            sf.write(folder / (label + ".wav"), y, fs, subtype="FLOAT")
            sf.write(folder / (label + "-matched.wav"), y * gain, fs, subtype="FLOAT")
            row["matching_gain"][label] = gain
        report["cases"][name] = row
        if name.startswith(("edited-TECHS", "edited-overlapping")):
            row["events"] = {
                label: metrics(x[: 7 * fs // 4], y[: 7 * fs // 4], fs, 0.25)
                for label, y in versions.items()
                if label != "DI"
            }
    # This recorded edit distinguished the extra pick analysis from the
    # four-band-only trial. Require useful recovery even on the last repick.
    repicks = report["cases"]["edited-TECHS-P1-204"]["events"]
    for previous, current in zip(
        repicks["1.7.1-factory"][1:], repicks["1.7.2-factory"][1:]
    ):
        assert (
            current["rise_db"] > 2.3 and current["rise_db"] > previous["rise_db"] + 0.2
        ), current
    (out / "measurements.json").write_text(
        json.dumps(report, indent=2, allow_nan=False) + "\n"
    )
    with zipfile.ZipFile(
        out.parent / "ElectroBow-1.7.2-audition.zip", "w", zipfile.ZIP_DEFLATED
    ) as z:
        for name in [
            "LISTENING.txt",
            "ATTRIBUTION.md",
            "Q-LICENSE",
            "SHA256SUMS",
            "measurements.json",
        ]:
            z.write(out / name, name)
        for name in [
            "GLines1",
            "riff_0_0",
            "edited-overlapping-low-E",
            "edited-TECHS-P1-204",
            "synthetic-changing-strums",
            "techs-P1-Bendings",
            "techs-P1-PalmMute",
            "vaisvil-low-e-stroke",
        ]:
            for path in (out / name).glob("*-matched.wav"):
                z.write(path, path.relative_to(out))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ["host", "plugin", "binary", "out"]:
        p.add_argument(name, type=Path)
    p.add_argument(
        "--compare",
        type=Path,
        help="Also render matched comparisons against this earlier VST3",
    )
    args = p.parse_args()
    host = Host(args.host, args.plugin)
    stage_study(host, args.binary, args.out)
    if args.compare:
        comparison(Host(args.host, args.compare), host, args.out.parent / "listening")
