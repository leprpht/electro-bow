"""Drive the production GTK file picker under a private Xvfb display.

Run on Linux with xvfb-run, dbus-run-session, xdotool and zenity installed:
    python3 tools/ci/file_dialog_smoke.py build/ElectroBowEditorSmokeTests
"""

import math
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import wave


def accept_file(editor, slot, path):
    title = f"^Load Sample {slot}$"
    deadline = time.monotonic() + 40
    while time.monotonic() < deadline and editor.poll() is None:
        result = subprocess.run(
            ["xdotool", "search", "--onlyvisible", "--name", title], capture_output=True, text=True
        )
        if result.returncode == 0 and result.stdout.strip():
            window = result.stdout.splitlines()[0]
            break
        time.sleep(0.1)
    else:
        raise RuntimeError(f"Native picker for Sample {slot} did not open")

    # Target only the matching picker window on the X server this script started.
    def visible():
        matches = subprocess.run(
            ["xdotool", "search", "--onlyvisible", "--name", title], capture_output=True, text=True
        )
        return window in matches.stdout.splitlines()

    subprocess.run(["xdotool", "windowfocus", "--sync", window], check=True)
    # The fresh test home contains exactly two files, sorted by name. Activate
    # their rows rather than pasting a path into GTK's asynchronous location entry.
    # A mapped chooser can precede its populated list; retry on the same window.
    for _ in range(10):
        time.sleep(0.3)
        if not visible():
            break
        # A picker may close during the Return key-down, before xdotool sends
        # key-up. The editor subsequently verifies the filename and audio.
        result = subprocess.run(
            ["xdotool", "key", "--window", window, "Home" if slot == "A" else "End", "Return"],
            capture_output=True, text=True,
        )
        if result.returncode and visible():
            raise RuntimeError(f"Unable to drive the {slot} picker: {result.stderr}")
    if visible():
        raise RuntimeError(f"Native picker did not accept {path.name}")
    print(f"Submitted {path.name} in Sample {slot}", flush=True)


def drive(executable, directory):
    fixture_home = directory / "chooser-home"
    wav = fixture_home / "Picker B.wav"
    with wave.open(str(wav), "wb") as stream:
        stream.setparams((1, 2, 32000, 32000, "NONE", "not compressed"))
        # Four articulated notes provide a recognisable non-flat waveform.
        pcm = bytearray()
        for i in range(32000):
            note, phase = divmod(i, 8000)
            envelope = min(1.0, phase / 110) * math.exp(-phase / 1550)
            tone = math.sin(phase * (0.036 + 0.009 * note))
            pcm.extend(struct.pack("<h", round((10000 + note * 2000) * envelope * tone)))
        stream.writeframes(pcm)
    mp3 = fixture_home / "granular-tones-vbr.mp3"
    shutil.copyfile(Path(__file__).resolve().parents[2] / "tests" / "fixtures" / mp3.name, mp3)
    with subprocess.Popen([executable, "--file-dialogs"]) as editor:
        try:
            accept_file(editor, "A", mp3)
            accept_file(editor, "B", wav)
            if editor.wait(timeout=45) != 0:
                raise RuntimeError("The editor could not recall or render the selected files")
        finally:
            if editor.poll() is None:
                editor.terminate()


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[2] == "--driver":
        drive(Path(sys.argv[1]), Path(sys.argv[3]))
    elif len(sys.argv) == 2:
        with tempfile.TemporaryDirectory(prefix="electrobow-picker-") as tmp:
            fixture_home = Path(tmp) / "chooser-home"
            fixture_home.mkdir()
            env = dict(
                os.environ,
                HOME=str(fixture_home),
                XDG_CONFIG_HOME=f"{tmp}/config",
                XDG_CACHE_HOME=f"{tmp}/cache",
                XDG_DATA_HOME=f"{tmp}/data",
                GDK_BACKEND="x11",
                GTK_USE_PORTAL="0",
            )
            subprocess.run(
                ["xvfb-run", "-a", "dbus-run-session", "--", sys.executable, __file__,
                 str(Path(sys.argv[1]).resolve()), "--driver", tmp], env=env, check=True
            )
    else:
        raise SystemExit(__doc__)
