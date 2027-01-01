#!/usr/bin/env python3
"""Prints the Mac App Store's What's New for a version: packaging/app-store/notes.py VERSION"""

import re
import sys
import xml.etree.ElementTree as xml
from pathlib import Path

from connect import APP

# Apple refuses text about other systems, and the store's prev has no updater.
ELSEWHERE = re.compile(
    r"\b(Check for Updates|Raspberry|Linux|Windows|Wayland|X11|Hyprland|Omarchy|Flatpak|AppImage|Arch|Debian|MSI|winget)\b"
)


def notes(version):
    metadata = Path(__file__).resolve().parents[2] / APP["METADATA"]
    release = xml.parse(metadata).find(f"releases/release[@version='{version}']/description")
    if release is None:
        raise SystemExit(f"{APP['METADATA']} has no release {version}")
    paragraphs = []
    for each in release.iter():
        text = " ".join((each.text or "").split())
        kept = " ".join(one for one in re.split(r"(?<=[.!?]) ", text) if one and not ELSEWHERE.search(one))
        if kept:
            paragraphs.append(kept)
    return "\n".join(paragraphs)[:4000] or "Fixes and improvements."


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    print(notes(sys.argv[1]))
