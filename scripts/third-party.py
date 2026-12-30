"""Writes docs/THIRD-PARTY.md: the libraries and fonts built into prev,
with their licenses. Run from the repository root after changing
dependencies:

    python3 scripts/third-party.py

With --texts FILE it writes the crates' own license texts to FILE
instead, which prev.app carries.
"""

import json
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "docs" / "THIRD-PARTY.md"

# What is built in but not a Rust crate, or whose crate carries C code
# with a license of its own.
BUNDLED = [
    ("PDFium", "BSD-3-Clause AND Apache-2.0", "draws and reads PDF pages; a library beside prev, built from Google's source by pdfium-binaries, or on RISC-V by pypdfium2, with the licenses of what is built into it in PDFIUM-LICENSES.txt", "https://pdfium.googlesource.com/pdfium/"),
    ("Tesseract", "Apache-2.0", "text recognition in scans, built from its source", "https://github.com/tesseract-ocr/tesseract"),
    ("Leptonica", "BSD-2-Clause", "pictures for Tesseract, built from its source", "http://www.leptonica.org"),
    ("tessdata_fast", "Apache-2.0", "the languages Tesseract reads; those of prev's interface come with the Mac App Store's prev, elsewhere they are downloaded when text recognition is turned on", "https://github.com/tesseract-ocr/tessdata_fast"),
    ("libheif", "LGPL-3.0-or-later", "HEIC and AVIF decoding; bundled on Windows and in the Flatpak, the system's elsewhere on Linux; not used on macOS", "https://github.com/strukturag/libheif"),
    ("libde265", "LGPL-3.0-or-later", "HEVC decoder for libheif; bundled on Windows and in the Flatpak", "https://github.com/strukturag/libde265"),
    ("libaom", "BSD-2-Clause", "AV1 decoder for libheif; bundled on Windows", "https://aomedia.googlesource.com/aom"),
    ("Microsoft Visual C++ runtime", "Microsoft Visual Studio license, distributable code", "MSVCP140.dll and VCRUNTIME140 DLLs that prev.exe and libheif load, bundled on Windows as Microsoft signs them", "https://learn.microsoft.com/cpp/windows/redistributing-visual-cpp-files"),
    ("wl-clipboard", "GPL-3.0-or-later", "clipboard images on Wayland, run as a separate program; bundled in the Flatpak", "https://github.com/bugaevc/wl-clipboard"),
    ("Roboto Flex", "OFL-1.1", "interface font", "https://github.com/googlefonts/roboto-flex"),
    ("Dancing Script", "OFL-1.1", "font for typed signatures", "https://github.com/googlefonts/DancingScript"),
    ("Material Symbols Rounded", "Apache-2.0", "icons", "https://github.com/google/material-design-icons"),
    ("smithay-clipboard", "MIT", "vendored with a drag and drop patch, see vendor/PATCHES.md", "https://github.com/Smithay/smithay-clipboard"),
    ("scramble-ui", "MIT OR Apache-2.0", "the Material Design 3 interface shared by Scramble Tools apps", "https://github.com/scrambletools/scramble-ui"),
    ("iced_graphics, iced_widget", "MIT", "with right to left text input patches, from scramble-ui's vendor/", "https://github.com/iced-rs/iced"),
    ("iced_wgpu", "MIT", "with a fallback to drawing on the CPU when the GPU's window surface cannot be set up, textures as large as the GPU allows, and mailbox presenting on Wayland, from scramble-ui's vendor/", "https://github.com/iced-rs/iced"),
    ("winit", "Apache-2.0", "vendored with patches for the keyboard layout in use, the files macOS opens, drag and drop, cursors, the standard arrow where a hand is asked for, and sizes a window takes at once on Wayland, see vendor/PATCHES.md", "https://github.com/rust-windowing/winit"),
    ("KDE's blur protocol", "LGPL-2.1-or-later", "the description of the window blur, compiled into prev on Linux by the crate wayland-protocols-plasma", "https://invent.kde.org/libraries/plasma-wayland-protocols"),
    ("zbus", "MIT", "vendored with the fix of RUSTSEC-2026-0724, see vendor/PATCHES.md", "https://github.com/z-galaxy/zbus"),
]


def dependencies():
    """Every package the prev binary is built from, but prev's own."""
    metadata = json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--format-version", "1", "--locked"], cwd=ROOT
        )
    )
    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    root = next(id for id, package in packages.items() if package["name"] == "prev")
    seen, stack = set(), [root]
    while stack:
        id = stack.pop()
        if id in seen:
            continue
        seen.add(id)
        for dep in nodes[id]["deps"]:
            # Build scripts and normal dependencies end up in the binary or
            # shape it; development dependencies do not.
            if any(kind["kind"] in (None, "build") for kind in dep["dep_kinds"]):
                stack.append(dep["pkg"])
    own = {"prev", "prev-image", "prev-assist", "prev-pdf", "prev-store", "prev-tesseract"}
    return sorted(
        (packages[id] for id in seen if packages[id]["name"] not in own),
        key=lambda package: (package["name"], package["version"]),
    )


def texts(crates):
    """The license files of the crates, each text once, under the crates
    it is for."""
    crates_of = defaultdict(list)
    for package in crates:
        folder = Path(package["manifest_path"]).parent
        name = f'{package["name"]} {package["version"]}'
        for file in sorted(folder.iterdir()):
            named = file.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT"))
            if named and file.is_file():
                text = file.read_text(encoding="utf-8", errors="replace").strip()
                if name not in crates_of[text]:
                    crates_of[text].append(name)
    rule = "=" * 72
    return "\n".join(
        f"{rule}\n{', '.join(names)}\n{rule}\n\n{text}\n" for text, names in crates_of.items()
    )


def main():
    crates = dependencies()
    if sys.argv[1:2] == ["--texts"]:
        Path(sys.argv[2]).write_text(texts(crates), encoding="utf-8")
        return
    by_license = defaultdict(list)
    for package in crates:
        license = package.get("license") or "see the crate"
        by_license[license].append(f'{package["name"]} {package["version"]}')
    lines = [
        "# Third-party components",
        "",
        "prev is licensed under the GNU General Public License, version 3 or",
        "later (see LICENSE), or a commercial license from Scramble Tools LLC,",
        "which covers only its own code. prev is built from the components below,",
        "each under its own license. This file is generated by",
        "`scripts/third-party.py`.",
        "",
        "## Bundled libraries and fonts",
        "",
        "| Component | License | Use |",
        "|---|---|---|",
    ]
    for name, license, use, url in BUNDLED:
        lines.append(f"| [{name}]({url}) | {license} | {use} |")
    lines += [
        "",
        f"## Rust crates ({len(crates)})",
        "",
        "Grouped by license, as each crate declares it. Not every crate is in",
        "every system's build: rawler, under the LGPL, is not in the macOS one.",
        "",
    ]
    for license in sorted(by_license, key=lambda license: (-len(by_license[license]), license)):
        lines.append(f"### {license}")
        lines.append("")
        lines.append(", ".join(by_license[license]))
        lines.append("")
    OUTPUT.write_text("\n".join(lines))
    print(f"wrote {OUTPUT.relative_to(ROOT)}: {len(crates)} crates")


if __name__ == "__main__":
    main()
