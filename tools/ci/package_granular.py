"""Verify and archive the native 2.x bundle on the runner that built it."""

import argparse
from pathlib import Path
import re
import subprocess
from zipfile import ZIP_DEFLATED, ZipFile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=("macos", "windows", "linux", "linux-arm64"))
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
        "linux-arm64": f"aarch64-linux/{name}.so",
    }[args.platform]
    binary = bundle / "Contents" / payload
    if not binary.is_file() or not binary.stat().st_size:
        parser.error(f"Missing native payload {binary}")
    cache = (args.build_dir / "CMakeCache.txt").read_text(encoding="utf-8")
    version = re.search(r"^CMAKE_PROJECT_VERSION:STATIC=(.+)$", cache, re.MULTILINE)
    if not version:
        parser.error("Cannot determine the CMake project version")
    manifest = (bundle / "Contents/Resources/moduleinfo.json").read_text(encoding="utf-8")
    # Steinberg's manifest writer emits trailing commas. Check its identity fields
    # directly, preserving the SDK-generated file byte-for-byte in the archive.
    for field, value in (("Name", name), ("Vendor", "Unholy People"), ("Version", version[1])):
        if not re.search(rf'"{field}"\s*:\s*"{re.escape(value)}"', manifest):
            parser.error(f"Unexpected {field} in VST3 manifest")
    if args.platform == "macos":
        subprocess.run(["codesign", "--verify", "--deep", "--strict", bundle], check=True)
        subprocess.run(["lipo", binary, "-verify_arch", "arm64", "x86_64"], check=True)

    # Pack here so GitHub's artifact transport cannot strip Unix mode bits.
    args.output.mkdir(parents=True, exist_ok=True)
    archive = args.output / f"ElectroBow-Granular-vst3-{args.platform}.zip"
    project = Path(__file__).resolve().parents[2]
    match = re.search(r"^JUCE_PATH:PATH=(.+)$", cache, re.MULTILINE)
    if not match:
        parser.error("Cannot locate the JUCE checkout used by this build")
    juce = Path(match.group(1).strip())
    ui = project / "UI"
    # Ship the dependency notices with binary-only downloads as well as source.
    notices = {
        juce / "LICENSE.md": "JUCE-LICENSE.md",
        juce / "JUCE.spdx.json": "JUCE.spdx.json",
        ui / "src/assets/fonts/BarlowCondensed-LICENSE.txt": "BarlowCondensed-LICENSE.txt",
    }
    for package in ("react", "react-dom", "scheduler"):
        notices[ui / "node_modules" / package / "LICENSE"] = package + "-LICENSE.txt"
    for filename in ("LICENSE.md", "LICENSE-AGPL.md", "LICENSE-JUCE.md"):
        notices[ui / "node_modules/@juce-framework/webview" / filename] = "webview-" + filename
    with ZipFile(archive, "w", compression=ZIP_DEFLATED) as output:
        output.write(project / "docs/granular/install.md", "INSTALL.md")
        for path, dest in notices.items():
            output.write(path, "Notices/" + dest)
        for path in sorted(bundle.rglob("*")):
            if path.is_file():
                output.write(path, path.relative_to(root))
    with ZipFile(archive) as check:
        if check.testzip() is not None or binary.relative_to(root).as_posix() not in check.namelist():
            parser.error("Incomplete release archive")
    print(archive)


if __name__ == "__main__":
    main()
