"""Verify and archive the native 2.x bundle on the runner that built it."""

import argparse
from pathlib import Path
import re
import subprocess
from zipfile import ZIP_DEFLATED, ZipFile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=("macos", "windows", "linux"))
    parser.add_argument("--build-dir", type=Path, default=Path("build"))
    parser.add_argument("--output", type=Path, default=Path("package"))
    args = parser.parse_args()
    name = "ElectroBow Granular"
    root = args.build_dir / "ElectroBow_artefacts" / "Release" / "VST3"
    bundle = root / (name + ".vst3")
    payload = {
        "macos": f"MacOS/{name}",
        "windows": f"x86_64-win/{name}.vst3",
        "linux": f"x86_64-linux/{name}.so",
    }[args.platform]
    binary = bundle / "Contents" / payload
    if not binary.is_file() or not binary.stat().st_size:
        parser.error(f"Missing native payload {binary}")
    manifest = (bundle / "Contents/Resources/moduleinfo.json").read_text(encoding="utf-8")
    # Steinberg's manifest writer emits trailing commas. Check its identity fields
    # directly, preserving the SDK-generated file byte-for-byte in the archive.
    for field, value in (("Name", name), ("Vendor", "Unholy People"), ("Version", "2.0.0")):
        if not re.search(rf'"{field}"\s*:\s*"{re.escape(value)}"', manifest):
            parser.error(f"Unexpected {field} in VST3 manifest")
    if args.platform == "macos":
        subprocess.run(["codesign", "--verify", "--deep", "--strict", bundle], check=True)
        subprocess.run(["lipo", binary, "-verify_arch", "arm64", "x86_64"], check=True)

    # Pack here so GitHub's artifact transport cannot strip Unix mode bits.
    args.output.mkdir(parents=True, exist_ok=True)
    archive = args.output / f"ElectroBow-Granular-vst3-{args.platform}.zip"
    with ZipFile(archive, "w", compression=ZIP_DEFLATED) as output:
        for path in sorted(bundle.rglob("*")):
            if path.is_file():
                output.write(path, path.relative_to(root))
    with ZipFile(archive) as check:
        if check.testzip() is not None or binary.relative_to(root).as_posix() not in check.namelist():
            parser.error("Incomplete release archive")
    print(archive)


if __name__ == "__main__":
    main()
