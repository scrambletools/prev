#!/usr/bin/env python3
"""Tries the Mac App Store's prev in the App Sandbox, as a user and an
agent would use it:

    packaging/macos/bundle.sh --app-store --arch arm64 --out target/store
    packaging/macos/sandbox-test.py target/store/prev-dev.app

macOS holds a development build signed ad hoc to the same sandbox as the
store's. The files are opened as Finder opens them, with `open`, and
changed through `prev --mcp`. For a Mac nobody else uses: it writes to the
home folder and to Downloads, and clears the development build's
settings.
"""

import plistlib
import re
import shutil
import struct
import subprocess
import sys
import zlib
from pathlib import Path

from agent import Agent, run, wait_for

AGENT = "sandbox-test"
# What the App Store turns down: symbols of the window server's private
# library, and AppKit's undocumented cursors.
PRIVATE = [r"_?CGS[A-Z]\w+", r"_window\w*Cursor", "busyButClickableCursor", r"_helpCursor", r"_zoom(In|Out)Cursor"]

app = Path(sys.argv[1]).resolve()
program = app / "Contents/MacOS/prev"
failures = []


def check(what, right, detail=""):
    print(f"{'ok  ' if right else 'FAIL'} {what}" + (f": {detail}" if detail and not right else ""), flush=True)
    if not right:
        failures.append(what)


def pdf():
    """A page with nothing on it."""
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] >>",
    ]
    out, places = b"%PDF-1.4\n", []
    for number, body in enumerate(objects, 1):
        places.append(len(out))
        out += b"%d 0 obj\n%s\nendobj\n" % (number, body)
    start = len(out)
    out += b"xref\n0 4\n0000000000 65535 f \n" + b"".join(b"%010d 00000 n \n" % place for place in places)
    return out + b"trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % start


def png(width, height):
    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

    rows = b"".join(b"\0" + b"\x30\x80\xc0" * width for _ in range(height))
    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


def running():
    return run("pgrep", "-f", f"^{program}$").stdout.split()


def quit_prev():
    if running():
        run("kill", *running())
        wait_for(lambda: not running(), 10)


# The bundle.
signed = run("codesign", "-d", "--entitlements", "-", "--xml", app).stdout
check("signed for the sandbox", "com.apple.security.app-sandbox" in signed, signed)
names = run("nm", "-u", program).stdout + run("strings", "-a", program).stdout
found = sorted({match for name in PRIVATE for match in re.findall(rf"^{name}$", names, re.M) if match})
check("no private API", not re.search("|".join(rf"^(?:{name})$" for name in PRIVATE), names, re.M), str(found))
languages = list((app / "Contents/Resources/tessdata").glob("*.traineddata"))
check("comes with the languages of text recognition", len(languages) == 119, str(len(languages)))
info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
bundle = info["CFBundleIdentifier"]

# Its first start makes its container, where the agent is let in.
quit_prev()
print(run(program, "--version").stdout.strip())
container = Path.home() / "Library/Containers" / bundle / "Data"
check("has a container", bool(wait_for(container.is_dir, 10)), str(container))
support = container / "Library/Application Support/prev-dev"
shutil.rmtree(support, ignore_errors=True)
support.mkdir(parents=True)
(support / "prev-dev.toml").write_text(f'allowed-agents = ["{AGENT}"]\n')

folder = Path.home() / "prev sandbox test"
shutil.rmtree(folder, ignore_errors=True)
folder.mkdir()
document, picture, other = folder / "document.pdf", folder / "picture.png", folder / "other.pdf"
document.write_bytes(pdf())
other.write_bytes(pdf())
picture.write_bytes(png(60, 40))

# Files opened from Finder.
run("open", "-a", app, document, check=True)
run("open", "-a", app, picture, check=True)
agent = Agent(program, AGENT)


opened = wait_for(lambda: agent.window_of("document.pdf") and agent.window_of("picture.png"))
check("opens files from Finder", bool(opened), str(agent.windows()))
if not opened:
    raise SystemExit("nothing more to try")

# Edits save over the file, though prev may write nothing else there.
before = document.read_bytes()
worked, said = agent.call("add_note", window=agent.window_of("document.pdf"), page=1, x=50, y=100, text="A note")
check("adds a note", worked, said)
check("saves the document", bool(wait_for(lambda: document.read_bytes() != before)))
saved = document.read_bytes()
check("saves it whole", saved.startswith(b"%PDF") and b"%%EOF" in saved[-32:])
before = picture.read_bytes()
worked, said = agent.call("rotate", window=agent.window_of("picture.png"), degrees=90)
check("rotates the picture", worked, said)
check("saves the picture", bool(wait_for(lambda: picture.read_bytes() != before)))
check("saves it turned", struct.unpack(">II", picture.read_bytes()[16:24]) == (40, 60))
left = sorted(file.name for file in folder.iterdir())
check("leaves no files behind", left == ["document.pdf", "other.pdf", "picture.png"], str(left))
check("keeps versions", any("version" in str(file) for file in support.rglob("*")), str(list(support.rglob("*"))[:20]))

# What the user has not opened stays closed.
worked, said = agent.call("open_file", path=str(other))
check("cannot open other files, and says why", not worked and "App Store" in said, said)
worked, said = agent.call("export", window=agent.window_of("document.pdf"), path=str(folder / "out.png"))
check("cannot export elsewhere, and says why", not worked and "Downloads" in said, said)
export = Path.home() / "Downloads/prev sandbox test.png"
export.unlink(missing_ok=True)
worked, said = agent.call("export", window=agent.window_of("document.pdf"), path=str(export))
check("exports to Downloads", worked and bool(wait_for(export.is_file)), said)
export.unlink(missing_ok=True)

# After a restart, the files opened before are still open to it. The
# agent starts it, as it is not running.
agent.close()
quit_prev()
agent = Agent(program, AGENT)
check("an agent starts it", bool(wait_for(running, 10)))
worked, said = agent.call("open_file", path=str(document))
check("opens a recent file after a restart", worked, said)
before = document.read_bytes()
worked, said = agent.call("add_note", page=1, x=100, y=200, text="Another")
check("saves a recent file after a restart", worked and bool(wait_for(lambda: document.read_bytes() != before)), said)
agent.close()
if len(sys.argv) > 2:
    run("screencapture", "-x", sys.argv[2])
quit_prev()
shutil.rmtree(folder)

if failures:
    raise SystemExit(f"{len(failures)} checks failed")
