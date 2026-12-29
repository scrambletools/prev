#!/usr/bin/env python3
"""Takes the Mac App Store's screenshots, 2880x1800, of the store's prev
on a Mac nobody else uses:

    clang -fobjc-arc -framework Cocoa -o display packaging/app-store/display.m
    ./display packaging/app-store/background.png &
    packaging/app-store/screenshots.py target/store/prev.app OUT

`display` adds a screen as sharp as a MacBook's, which GitHub's Macs lack.
Off a Mac, given prev's program, it shows the same on the X display, to
try the scenes.
"""

import plistlib
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "macos"))
from agent import Agent, run, wait_for  # noqa: E402

MAC = sys.platform == "darwin"
app, out = Path(sys.argv[1]).resolve(), Path(sys.argv[2])
program = app / "Contents/MacOS/prev" if MAC else app
out.mkdir(parents=True, exist_ok=True)
NAME = "screenshots"

# Its own settings and a signature, in its container.
run(program, "--version")
if MAC:
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    container = Path.home() / "Library/Containers" / info["CFBundleIdentifier"]
    support = container / "Data/Library/Application Support" / info["CFBundleName"]
    settings, signatures = support / f'{info["CFBundleName"]}.toml', support / "signatures"
else:
    settings = Path.home() / ".config/prev-dev.toml"
    signatures = Path.home() / ".local/share/prev-dev/signatures"
settings.parent.mkdir(parents=True, exist_ok=True)
settings.write_text(
    f'appearance = "light"\nsystem-accent = false\nallowed-agents = ["{NAME}"]\n[ask-before]\nsigning = false\n'
)
signatures.mkdir(parents=True, exist_ok=True)
shutil.copy(HERE / "documents/signature.png", signatures / "1.png")
(signatures / "index.toml").write_text('[[signature]]\nfile = "1.png"\ndescription = "Full name"\ncreated = 1\n')

folder = Path.home() / "Documents/Garden"
shutil.rmtree(folder, ignore_errors=True)
shutil.copytree(HERE / "documents", folder, ignore=shutil.ignore_patterns("signature.png"))

if MAC:
    subprocess.run(["open", "-a", str(app)], check=True)
else:
    subprocess.Popen([str(program)])
time.sleep(4)
agent = Agent(program, NAME)


def call(tool, **arguments):
    worked, said = agent.call(tool, **arguments)
    if not worked:
        raise SystemExit(f"{tool} {arguments}: {said}")


def show(name):
    """Opens a document in a window of its own, the only one."""
    if MAC:
        subprocess.run(["open", "-a", str(app), str(folder / name)], check=True)
    else:
        call("open_file", path=str(folder / name))
    window = wait_for(lambda: agent.window_of(name))
    for other in agent.windows():
        if other["window"] != window:
            call("close_window", window=other["window"])
    call("set_window", window=window, x=70, y=66, width=1300, height=794)
    time.sleep(1)
    return window


def take(name):
    time.sleep(2.5)
    file = out / f"{name}.png"
    if MAC:
        subprocess.run(["screencapture", "-x", "-D", "1", str(file)], check=True)
    else:
        subprocess.run(["import", "-window", "root", str(file)], check=True)
    print(file, flush=True)


show("Plot application.pdf")
call("show_panel", panel="markup_bar")
for name, value in [
    ("name", "Jordan Example"),
    ("email", "jordan@example.org"),
    ("address", "12 Alder Street"),
    ("grow", "Tomatoes, peppers and basil, and a row of sunflowers with our kids."),
    ("date", "January 5, 2026"),
]:
    call("fill_field", page=1, name=name, value=value)
for name in ["family", "workdays", "youth", "agree"]:
    call("fill_field", page=1, name=name, checked=True)
call("highlight", page=1, text="garden without chemical pesticides", color="#ffdb33")
call("add_shape", page=1, shape="ellipse", box=[44, 276, 178, 314], color="#d93025", line_width=2)
call("add_text_box", page=1, x=300, y=538, text="Near the water tap, please", font_size=13, text_color="#1a73e8", border="none", fill="none")
call("place_signature", page=1, signature="Full name", box=[56, 566, 300, 618])
call("set_zoom", percent=130)
call("scroll_to", page=1, x=306, y=455)
take("1-fill-and-sign")

show("Annual report.pdf")
call("show_panel", panel="contents")
call("highlight", page=2, text="Two years ago this ground was a parking lot.", color="#ffdb33")
call("set_view_mode", mode="two_pages")
call("set_zoom", fit="page")
call("go_to_page", page=2)
take("2-read")

show("Evening sail.jpg")
call("adjust_color", contrast=0.15, saturation=1.2, temperature=0.15)
call("show_panel", panel="adjust_color")
call("set_zoom", fit="page")
take("3-adjust-photos")

show("Planting plan.md")
take("4-markdown")

show("Annual report.pdf")
call("set_view_mode", mode="continuous")
call("show_panel", panel="markup_bar")
call("show_panel", panel="notes")
call("highlight", page=3, text="squash had its best year yet", color="#ffdb33")
call("add_shape", page=3, shape="ellipse", box=[284, 168, 350, 372], color="#d93025", line_width=2.5)
call("add_text_box", page=3, x=362, y=176, text="Best month ever!", font_size=15, text_color="#d93025", border="none", fill="none")
call("add_note", page=3, x=520, y=120, text="Thank the food bank by name here.")
call("set_zoom", percent=115)
call("scroll_to", page=3, x=306, y=230)
take("5-mark-up")

agent.close()
shutil.rmtree(folder)
