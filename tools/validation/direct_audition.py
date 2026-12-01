"""Common-gain renders and diagnostics from two actual VST3s. Run from repository root."""

import argparse
import hashlib
import json
import shutil
import subprocess
import zipfile
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
import soundfile as sf
from guitar_sources import strum
from scipy.signal import welch

FIXTURES = Path("tools/validation/fixtures/acoustic")
Q_AUDIO = Path("ThirdParty/q/test/audio_files")
FULL = (50, 1, 0.5, 0.5, 0.5, 0.5)
SHAPED = (50, 0, 0.5, 0.5, 0.5, 0.5)


def hash_file(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def db(x):
    return 20 * np.log10(np.maximum(x, 1e-12))


def rms(x):
    return np.sqrt(np.mean(np.square(x, dtype=np.float64)))


def windows(x, rate):
    size = round(0.020 * rate)
    return np.sqrt(
        np.mean(x[: len(x) // size * size].reshape(-1, size).astype(float) ** 2, axis=1)
    )


def brightness(x, rate):
    # Integrated power ratio, invariant to overall gain. Common analysis interval
    # excludes the recorded lead-in and bounded end edit on the paired TECHS takes.
    freq, psd = welch(x[round(0.27 * rate) : round(0.55 * rate)], rate, nperseg=2048)
    upper = psd[(freq >= 800) & (freq < 6000)].sum()
    lower = psd[(freq >= 70) & (freq < 800)].sum()
    return float(10 * np.log10(upper / lower)) if min(upper, lower) > 1e-20 else None


class Host:
    def __init__(self, path, plugin):
        self.host = path
        self.plugin = plugin.resolve()

    def render(self, x, rate, controls=FULL, block=127, state=()):
        cmd = [
            self.host,
            self.plugin,
            rate,
            1 if x.ndim == 1 else x.shape[1],
            block,
            *controls,
            *state,
        ]
        result = subprocess.run(
            list(map(str, cmd)),
            input=x.astype("<f4").tobytes(),
            stdout=subprocess.PIPE,
            check=True,
        )
        y = np.frombuffer(result.stdout, dtype="<f4").reshape(x.shape)
        assert np.isfinite(y).all() and np.max(np.abs(y)) <= 0.980001
        return y


def cases():
    for path in sorted(FIXTURES.glob("*.wav")):
        x, fs = sf.read(path, dtype="float32")
        yield path.stem, x, fs, str(path)
        if path.name == "techs-P1-132.wav":
            yield "edited-upper-register", x[::4], fs, str(path) + " (4x playback rate)"
        if path.name == "techs-P2-204.wav":
            yield (
                "edited-repicks",
                np.r_[x[: fs // 2], x[: fs // 3], x],
                fs,
                str(path) + " (three edited attacks)",
            )
    for name in (
        "1a-Low-E",
        "Slide G",
        "harmonic D",
        "Hammer-Pull High E",
        "GStaccato",
    ):
        path = Q_AUDIO / (name + ".wav")
        x, fs = sf.read(path, dtype="float32")
        yield (
            "Q-" + name,
            x[: fs * 5],
            fs,
            str(path) + " (up to first five seconds, local evaluation)",
        )
    chord, fs = strum()
    yield (
        "Q-layered-D",
        chord,
        fs,
        "Four staggered recorded Q strings, each at 0.35 gain, 23 ms spacing; local evaluation",
    )
    fs = 48000
    t = np.arange(3 * fs) / fs
    for name, freqs, spacing in [
        ("power-chord", [73.416, 110, 146.832], 0.012),
        ("open-E", [82.407, 123.47, 164.81, 207.65, 246.94, 329.63], 0.018),
        ("arpeggio", [110, 164.81, 220, 261.63, 329.63], 0.17),
        ("calibrated-decay", [110], 0.0),
    ]:
        x = np.zeros_like(t)
        for k, hz in enumerate(freqs):
            age = np.maximum(0, t - spacing * k)
            p = 2 * np.pi * hz * age
            x += (
                (0.25 / len(freqs))
                * np.exp(-3.2 * age)
                * (np.sin(p) + 0.25 * np.sin(3 * p))
            )
        yield (
            "synthetic-" + name,
            x.astype("f4"),
            fs,
            "Synthetic partials with exponential decay",
        )


def diagnostics(host):
    fs = 48000
    t = np.arange(fs) / fs

    def tone(hz):
        return np.sin(2 * np.pi * hz * t)

    def amp(x, hz):
        y = x[fs // 2 :]
        window = np.hanning(len(y))
        return (
            2
            * abs(np.sum(window * y * np.exp(-2j * np.pi * hz * t[fs // 2 :])))
            / window.sum()
        )

    controls = (0, 1, 0, 1, 1, 0.5)
    results = {}
    for level in (0.05, 0.25, 0.6):
        x = level * tone(200)
        y = host.render(x, fs, controls)
        third = db(amp(y, 600) / amp(y, 200))
        results[f"sine_{level}"] = {
            "third_dbc": third,
            "fundamental_db": db(amp(y, 200) / level),
            "dc_fs": float(np.mean(y[fs // 2 :])),
        }
        assert -3 < results[f"sine_{level}"]["fundamental_db"] < 2
        assert abs(results[f"sine_{level}"]["dc_fs"]) < 1e-4
    x = 0.18 * (tone(187) + tone(233))
    y = host.render(x, fs, controls)
    results["imd_dbc"] = float(
        np.max([db(amp(y, f) / amp(y, 187)) for f in (46, 141, 279)])
    )
    assert results["imd_dbc"] < -28, results
    y = host.render(0.45 * tone(9700), fs, controls)
    # First two foldback products from odd harmonics.
    results["alias_dbc"] = float(
        max(db(amp(y, f) / amp(y, 9700)) for f in (18900, 500))
    )
    assert results["alias_dbc"] < -65
    x = 0.0002 * tone(50) + np.random.default_rng(42).normal(0, 0.0001, fs)
    y = host.render(x, fs, FULL)
    results["idle_hum_noise_gain_db"] = db(rms(y[fs // 2 :]) / rms(x[fs // 2 :]))
    assert abs(results["idle_hum_noise_gain_db"]) < 2
    # Track each independently moving string with its injected phase in 80 ms windows.
    p = 2 * np.pi * np.cumsum(120 + 1.6 * np.sin(2 * np.pi * 5 * t)) / fs
    q = (
        2
        * np.pi
        * np.cumsum(
            345 + 48 * np.clip((t - 0.35) / 0.2, 0, 1) + 2 * np.sin(2 * np.pi * 7 * t)
        )
        / fs
    )
    x = (0.13 * np.sin(p) + 0.06 * np.sin(q) * (t < 0.8)).astype("f4")
    y = host.render(x, fs)
    changes = []
    for start in np.arange(0.16, 0.91, 0.05):
        sl = slice(round(start * fs), round((start + 0.08) * fs))
        for phase in [p, q] if start + 0.08 < 0.8 else [p]:
            ref = np.hanning(len(phase[sl])) * np.exp(-1j * phase[sl])
            changes.append(db(abs(np.sum(y[sl] * ref) / np.sum(x[sl] * ref))))
    results["moving_string_gain_db_range"] = [min(changes), max(changes)]
    assert np.max(np.abs(changes)) < 3
    # Exercise each dial on a decaying chord with high-frequency pick detail.
    x = (
        0.30 * tone(142) + 0.12 * tone(394) + 0.1 * tone(2310) + 0.05 * tone(3800)
    ) * np.exp(-3.2 * t)
    results["dial_difference_rms_over_full"] = {}
    base = host.render(x, fs, FULL)
    for i, name in enumerate(
        ("Attack", "Character", "Noise", "Saturation", "Movement", "Out")
    ):
        controls = list(FULL)
        controls[i] = 0
        diff = rms(host.render(x, fs, controls) - base) / rms(base)
        assert diff > 0.001, name
        results["dial_difference_rms_over_full"][name] = diff
    return results


def packaged_boundaries(host):
    rows = []
    rng = np.random.default_rng(128)
    for fs in (
        1000,
        4000,
        8000,
        22050,
        32000,
        44100,
        48000,
        88200,
        96000,
        176400,
        192000,
        384000,
    ):
        for channels in (1, 2):
            x = rng.uniform(-0.25, 0.25, (2048, channels)).astype("f4")
            if channels == 2:
                x[:, 1] = 0
            neutral = host.render(x, fs, (0, 0, 1, 1, 1, 0.5), 17)
            error = float(np.max(np.abs(neutral - x)))
            assert error < 1e-7
            a = host.render(x, fs, FULL, 16)
            b = host.render(x, fs, FULL, 1024)
            assert np.max(np.abs(a - b)) < 1e-7
            if channels == 2:
                assert np.all(a[:, 1] == 0)
            rows.append(
                {
                    "rate": fs,
                    "channels": channels,
                    "neutral_error": error,
                    "partition_error": float(np.max(np.abs(a - b))),
                }
            )
    return rows


def listening_sampler(out):
    guide = """ElectroBow 1.7.1 listening comparison

Start with the two recorded Low E attacks, then try the recorded bend and mute.
Within each folder compare DI, attack alone, the physical 1.7.0 engine, and
the Direct 1.7.1 engine at full Character. Factory uses half Character.
Each comparison uses the same input and independently RMS-matched playback.
Synthetic open E is a controlled six-string stimulus. The Vaisvil bow stroke
is a separate recording of a physical bow on an electric guitar.

Listen for the pick becoming a swell, the decay after the pick, individual
strings in the chord, bend continuity, and any pumping, grain or hiss.
No listener scores have been collected. Source credits are in ATTRIBUTION.md.
The full local listening directory also contains unnormalized float WAVs.
"""
    (out / "LISTENING.txt").write_text(guide)
    with zipfile.ZipFile(
        out.parent / "ElectroBow-1.7.1-audition.zip", "w", zipfile.ZIP_DEFLATED
    ) as archive:
        for name in (
            "LISTENING.txt",
            "ATTRIBUTION.md",
            "SHA256SUMS",
            "measurements.json",
        ):
            archive.write(out / name, name)
        for name in (
            "fsbs-E2_s1_soft_01",
            "fsbs-E2_s1_01",
            "techs-P1-Bendings",
            "techs-P1-PalmMute",
            "synthetic-open-E",
            "vaisvil-low-e-stroke",
        ):
            for path in sorted((out / name).glob("*-matched.wav")):
                archive.write(path, path.relative_to(out))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("host", "baseline", "plugin", "out"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for line in (FIXTURES / "SHA256SUMS").read_text().splitlines():
        sha, path = line.split("  ", 1)
        assert hash_file(Path(path)) == sha, path
    old, new = (Host(args.host, p) for p in (args.baseline, args.plugin))
    shutil.copy(FIXTURES / "ATTRIBUTION.md", args.out)
    shutil.copy(FIXTURES / "SHA256SUMS", args.out)
    shutil.copy(Q_AUDIO.parents[1] / "LICENSE", args.out / "Q-LICENSE")
    report = {
        "settings": FULL,
        "block": 127,
        "qualification": diagnostics(new),
        "package_boundaries": packaged_boundaries(new),
        "cases": {},
        "matching": "Equal whole-file RMS per case, common peak headroom. Gains apply only to matched files.",
        "reference": "Vaisvil is a separate performance; no paired bowed ground truth.",
        "q_recordings": "Local regression only. Vendored Q credits Joel de Guzman; performer and individual recording rights unspecified.",
    }
    for label, h in [("baseline", old), ("direct", new)]:
        image = h.plugin / "Contents/MacOS/ElectroBow"
        if image.is_file():
            report[label + "_sha256"] = hash_file(image)
    for name, audio, fs, source in cases():
        folder = args.out / name
        folder.mkdir(exist_ok=True)
        if name.startswith("vaisvil"):
            sf.write(folder / "bowed-reference.wav", audio, fs, subtype="FLOAT")
            sf.write(
                folder / "bowed-reference-matched.wav",
                audio * 0.08 / rms(audio),
                fs,
                subtype="FLOAT",
            )
            report["cases"][name] = {
                "source": source,
                "sample_rate": fs,
                "reference": True,
            }
            continue
        x = np.pad(audio, (0, round(1.3 * fs)))
        versions = {
            "DI": x,
            "attack": new.render(x, fs, SHAPED),
            "1.7.0": old.render(x, fs),
            "1.7.1": new.render(x, fs, FULL),
            "factory": new.render(x, fs, (50, 0.5, 0.5, 0.5, 0.5, 0.5)),
        }
        wet = versions["1.7.1"]
        before_protection = 4 * new.render(x, fs, (*FULL[:-1], 0.125))
        assert np.max(np.abs(before_protection)) < 3.919
        mask = np.abs(before_protection) > 1e-5
        reduction = np.maximum(0, -db(np.abs(wet[mask] / before_protection[mask])))
        levels = {label: rms(y) for label, y in versions.items()}
        target = min(
            0.08,
            *(
                0.89 * levels[label] / np.max(np.abs(y))
                for label, y in versions.items()
            ),
        )
        threshold = 0.01  # -40 dBFS RMS, same absolute threshold on every render
        row = {
            "source": source,
            "sample_rate": fs,
            "source_frames": len(audio),
            "pre_protection_peak": float(np.max(np.abs(before_protection))),
            "max_reduction_db": float(np.max(reduction)),
            "files": {},
        }
        for label, y in versions.items():
            gain = target / levels[label]
            sf.write(folder / (label + ".wav"), y, fs, subtype="FLOAT")
            sf.write(folder / (label + "-matched.wav"), y * gain, fs, subtype="FLOAT")
            active = np.flatnonzero(windows(y, fs) > threshold)
            row["files"][label] = {
                "gain_for_matching": gain,
                "rms": levels[label],
                "last_above_minus40_s": (active[-1] + 1) * 0.02 if len(active) else 0,
                "brightness_db": brightness(y, fs),
            }
        assert np.max(np.abs(wet[-fs // 5 :])) < 1e-8
        report["cases"][name] = row
        if name in ("synthetic-calibrated-decay", "Q-1a-Low-E", "synthetic-open-E"):
            fig, (ax, bx) = plt.subplots(2, 1, figsize=(8, 5.5), layout="constrained")
            for label in ("DI", "attack", "1.7.0", "1.7.1"):
                env = windows(versions[label], fs)
                ax.plot((np.arange(len(env)) + 0.5) * 0.02, db(env), label=label)
            ax.axhline(-40, ls=":", color="gray")
            ax.set(ylim=(-85, 0), ylabel="20 ms RMS (dBFS)", title=name)
            ax.legend()
            with np.errstate(
                divide="ignore"
            ):  # exact digital silence in the padded tail
                bx.specgram(wet, Fs=fs, NFFT=1024, noverlap=768, vmin=-95, vmax=-25)
            bx.set(ylim=(0, 3000), xlabel="Time (s)", ylabel="Output frequency (Hz)")
            fig.savefig(folder / "analysis.png", dpi=130)
            plt.close(fig)
        if name == "techs-P1-132":
            state = (args.out / "recall.bin").resolve()
            saved = new.render(x, fs, FULL, 17, ("save", state))
            recalled = new.render(x, fs, SHAPED, 1024, ("load", state))
            np.testing.assert_allclose(saved, wet, atol=1e-6, rtol=0)
            np.testing.assert_allclose(recalled, wet, atol=1e-6, rtol=0)
    (args.out / "measurements.json").write_text(
        json.dumps(report, indent=2, allow_nan=False) + "\n"
    )

    listening_sampler(args.out)


if __name__ == "__main__":
    main()
