"""Compile a disposable offline observer against an exact ElectroBow DSP source tree.

Only the copied tree receives the trace writes. Its output sample is checked
against the separately loaded, uninstrumented VST3 by continuous_audition.
"""

import argparse
import shutil
import subprocess
import tempfile
from pathlib import Path


def insert(path, anchor, code):
    source = path.read_text()
    if source.count(anchor) != 1:
        raise ValueError(f"Trace point moved: {path} {anchor}")
    path.write_text(source.replace(anchor, code + "\n" + anchor))


def build(source, binary):
    with tempfile.TemporaryDirectory() as work:
        root = Path(work) / "src"
        shutil.copytree(source, root)
        effect = root / "effect/mod.rs"
        strength = "strength[b]" if (root / "effect/articulation.rs").exists() else "0."
        insert(
            effect,
            "                    direct += shaped;",
            f"""                    crate::capture([x, lane[b].level, {strength},
                if x != 0. {{ shaped / x }} else {{ 1. }},
                if shaped != 0. {{ supported / shaped }} else {{ 1. }}, supported]);""",
        )
        insert(
            effect,
            "                let levels =",
            "                crate::capture(wet);",
        )
        insert(
            root / "instrument/mod.rs",
            "        self.output.process(channels, controls.out);",
            "        crate::capture([channels[0][0] as f64]);",
        )
        main = root / "lib.rs"
        with main.open("a") as f:
            f.write(
                """
use std::io::{Read, Write, BufWriter};
thread_local! { static TRACE: std::cell::RefCell<BufWriter<std::io::Stdout>> =
    std::cell::RefCell::new(BufWriter::new(std::io::stdout())); }
fn capture<const N: usize>(values: [f64; N]) {
    TRACE.with_borrow_mut(|out| for v in values { out.write_all(&v.to_le_bytes()).unwrap(); });
}
fn main() {
    let args: Vec<f64> = std::env::args().skip(1).map(|v| v.parse().unwrap()).collect();
    let mut stream = instrument::Instrument::new(args[0], 1, 1).unwrap();
    let p = InstrumentControls { attack_ms: args[1], character: args[2], noise: args[3],
        saturation: args[4], spectral_movement: args[5], out: args[6] };
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).unwrap();
    for bytes in input.chunks_exact(4) {
        let mut frame = [f32::from_le_bytes(bytes.try_into().unwrap())];
        stream.ingest(0, &frame);
        stream.render(&mut [&mut frame], p);
        capture([f64::from(frame[0])]);
    }
    TRACE.with_borrow_mut(|out| out.flush().unwrap());
}
"""
            )
        subprocess.run(
            ["rustc", "--edition=2024", "-O", main, "-o", binary], check=True
        )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    build(args.source, args.binary)
