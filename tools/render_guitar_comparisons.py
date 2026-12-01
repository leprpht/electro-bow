"""Render dry/wet pairs through the built VST3. Optional: pip install pedalboard soundfile numpy."""
import argparse
from pathlib import Path

import numpy as np
import soundfile as sf
from pedalboard import load_plugin


from validation.guitar_sources import excerpt, strum


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("plugin", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    cases = [
        ("low-E-swell", excerpt("1a-Low-E", 4.0, align=True),
         dict(attack_ms=240, bow_character=0.68, spectral_movement=0.85)),
        ("staccato", excerpt("GStaccato", 5.0),
         dict(attack_ms=35, bow_character=0.72, noise=0.3, saturation=0.65)),
        ("layered-D-chord", strum(),
         dict(attack_ms=115, bow_character=0.8, saturation=0.7, spectral_movement=0.85)),
        ("riff", excerpt("riff_0_0", 5.0, align=True),
         dict(attack_ms=22, bow_character=0.85, noise=0.55, spectral_movement=1.0)),
    ]
    for name, (dry, rate), settings in cases:
        # Taper the edit and include silence for the body decay. Identical
        # input gain on both files preserves level differences for audition.
        fade = min(len(dry), int(rate * 0.015))
        dry[-fade:] *= np.linspace(1.0, 0.0, fade)
        dry = np.pad(dry, (0, rate))
        effect = load_plugin(str(args.plugin.resolve()))
        for parameter, value in settings.items():
            setattr(effect, parameter, value)
        wet = effect.process(dry, rate, buffer_size=127)
        assert dry.shape == wet.shape and np.isfinite(wet).all() and np.max(np.abs(wet)) <= 0.980001
        # Check the packaged plugin's state and streaming behavior on each take.
        recalled = load_plugin(str(args.plugin.resolve()))
        recalled.raw_state = effect.raw_state
        assert recalled.reported_latency_samples == 0
        for block in (17, 1024):
            replay = recalled.process(dry, rate, buffer_size=block)
            np.testing.assert_allclose(replay, wet, rtol=0, atol=1e-6)
        for label, audio in [("dry", dry), ("wet", wet)]:
            sf.write(args.out / f"{name}-{label}.wav", audio, rate, subtype="PCM_24")


if __name__ == "__main__":
    main()
