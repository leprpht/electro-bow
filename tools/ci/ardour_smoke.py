"""Scan a Linux VST3 in Ardour, reopen an automated session, and export dry and frozen audio."""

import argparse
import array
import base64
import math
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import wave
import xml.etree.ElementTree as ET


def render(exporter: Path, session: Path, snapshot: str, env: dict) -> list[float]:
    exported = session / (snapshot + ".wav")
    subprocess.run(
        [exporter, "-b", "16", "-o", exported, session, snapshot],
        env=env, timeout=90, check=True,
    )
    with wave.open(str(exported), "rb") as wav:
        assert wav.getparams()[:4] == (2, 2, 48000, 96000), wav.getparams()
        pcm = array.array("h", wav.readframes(wav.getnframes()))
    if sys.byteorder == "big":
        pcm.byteswap()
    rms = [
        math.sqrt(sum((sample / 32768) ** 2 for sample in channel) / len(channel))
        for channel in (pcm[0::2], pcm[1::2])
    ]
    print(f"{snapshot}: 96000 stereo frames, RMS L {rms[0]:.6f}, R {rms[1]:.6f}")
    return rms


def snapshots(session: Path, frozen: bytes) -> None:
    # Produce two recall fixtures from Ardour's own saved session. Only the VST3
    # component state differs between them. The file paths inside it come from
    # the native fixture writer and must remain valid in this process.
    doc = ET.parse(session / "Granular qualification.ardour")
    noise = doc.find('.//Processor[@name="ACE Noise"]')
    insert = doc.find('.//Processor[@name="ElectroBow Granular"]')
    assert noise is not None and insert is not None
    noise.set("active", "0")
    doc.write(session / "Silent input.ardour", encoding="utf-8", xml_declaration=True)

    chunk = insert.find("vst3/chunk")
    assert chunk is not None and chunk.text
    original = base64.b64decode(chunk.text)
    assert original[:4] == b"VST3" and frozen[:4] == b"EBG2"
    # The VST3 preset header carries the processor class ID and chunk-list address.
    # Preserve the ID from the scanned binary and supply one component-state chunk.
    table_offset = 48 + len(frozen)
    preset = original[:40] + struct.pack("<Q", table_offset) + frozen
    preset += struct.pack("<4sI4sQQ", b"List", 1, b"Comp", 48, len(frozen))
    chunk.text = base64.b64encode(preset).decode("ascii")
    doc.write(session / "Frozen input.ardour", encoding="utf-8", xml_declaration=True)


def run(bundle: Path, fixture: Path) -> None:
    lua_hosts = sorted(
        Path("/usr/bin").glob("ardour[0-9]*-lua"),
        key=lambda path: int(path.name.removeprefix("ardour").removesuffix("-lua")),
    )
    if not lua_hosts:
        raise RuntimeError("Install Ardour with its Lua session tools before running this test")
    lua = lua_hosts[-1]
    suite = lua.name.removesuffix("-lua")
    scanner = Path("/usr/lib") / suite / "ardour-vst3-scanner"
    exporter = lua.with_name(suite + "-export")
    script = Path(__file__).with_name("ardour_session.lua").resolve()

    with tempfile.TemporaryDirectory(prefix="electrobow-ardour-") as directory:
        root = Path(directory)
        session = root / "session"
        # Separate Ardour settings and scan cache. The product stays in the build tree.
        env = dict(
            os.environ,
            XDG_CONFIG_HOME=str(root / "config"),
            XDG_CACHE_HOME=str(root / "cache"),
            XDG_DATA_HOME=str(root / "data"),
            VST3_PATH=str(bundle.parent),
        )
        scanner_env = dict(
            env, LD_LIBRARY_PATH=str(scanner.parent), ARDOUR_DLL_PATH=str(scanner.parent)
        )
        subprocess.run([scanner, "-f", bundle], env=scanner_env, check=True, timeout=90)
        for action in ("create", "verify"):
            subprocess.run([lua, script, action, session], env=env, check=True, timeout=90)
        # Ardour 8's Lua binding supports range markers, while its CLI export
        # uses the session marker. Select the saved two-second range for export.
        source = session / "Granular qualification.ardour"
        doc = ET.parse(source)
        locations = doc.find("Locations")
        assert locations is not None
        marker = locations.find('Location[@name="Two second export"]')
        assert marker is not None
        existing = locations.find('Location[@flags="IsSessionRange"]')
        if existing is not None:
            locations.remove(existing)
        marker.set("flags", "IsSessionRange")
        marker.set("name", "session")
        doc.write(source, encoding="utf-8", xml_declaration=True)
        dry = render(exporter, session, "Granular qualification", env)
        assert all(0.01 < rms < 0.3 for rms in dry), dry
        snapshots(session, fixture.read_bytes())
        silence = render(exporter, session, "Silent input", env)
        assert max(silence) < 0.0001, silence  # allow export dither
        frozen = render(exporter, session, "Frozen input", env)
        assert all(0.001 < rms < 0.8 for rms in frozen), frozen
        print(f"{suite} VST3 scan, automation, restore and frozen stereo export passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("fixture", type=Path, help="frozen.state from ElectroBowPrepareFrozenFixture")
    args = parser.parse_args()
    run(args.bundle.resolve(strict=True), args.fixture.resolve(strict=True))
