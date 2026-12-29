#!/usr/bin/env python3
"""Packages a Windows build of prev for the Microsoft Store, as MSIX.

  msix.py --source dist --out packages --arch x64|arm64
  msix.py --check [VERSION PACKAGE...]

The package holds the same files as the installer (see build.ps1) and is
not signed: the Store signs it. A test signs its own copy, as
msix-test.ps1 does. --layout stops once the package's files are laid out,
which works on any system. --check, before packages are submitted, refuses
the placeholders in msix/identity.env, and packages that are not prev's
for Intel and for ARM, of that version and with that identity.

Packaging needs Pillow for the icons, and makepri and makeappx from the
Windows SDK.
"""

import argparse
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree
import zipfile
from xml.sax.saxutils import escape

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ICONS = ROOT / "data/icons/hicolor"
MANIFEST = "AppxManifest.xml"


def identity():
    lines = (HERE / "msix/identity.env").read_text(encoding="utf-8").splitlines()
    return dict(line.split("=", 1) for line in lines if line and not line.startswith("#"))


def version():
    """prev's version in the Store's four parts, the last of which it keeps for itself."""
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    number = re.search(r'^version = "(.*)"', text, re.M)[1]
    if not re.fullmatch(r"[1-9]\d*\.\d+\.\d+", number):
        sys.exit(f"the Store takes no version like {number}")
    return number


def file_types():
    """The installer's file types."""
    text = (HERE / "prev.wxs").read_text(encoding="utf-8")
    return re.search(r"<\?define Extensions = (\S+) \?>", text)[1].split(";")


def languages():
    """prev's own languages, English first as the default."""
    found = sorted(path.name for path in (ROOT / "i18n").iterdir() if path.is_dir())
    return ["en-US"] + [tag for tag in found if tag != "en"]


def manifest(names, arch):
    values = {key: escape(value, {'"': "&quot;"}) for key, value in names.items()}
    values |= {
        "VERSION": version() + ".0",
        "ARCH": arch,
        "LANGUAGES": "\n    ".join(f'<Resource Language="{tag}" />' for tag in languages()),
        "FILE_TYPES": "\n              ".join(
            f"<uap:FileType>.{kind}</uap:FileType>" for kind in file_types()
        ),
    }
    text = (HERE / "msix" / MANIFEST).read_text(encoding="utf-8")
    return re.sub(r"@([A-Z_]+)@", lambda match: values[match[1]], text)


def icon(size, canvas=None):
    """prev's icon, from the drawing of that size if there is one, amid a clear canvas."""
    from PIL import Image

    drawn = ICONS / f"{size}x{size}/apps/run.prev.png"
    source = drawn if drawn.exists() else ICONS / "512x512/apps/run.prev.png"
    image = Image.open(source).convert("RGBA")
    if image.size != (size, size):
        image = image.resize((size, size), Image.Resampling.LANCZOS)
    if canvas is None:
        return image
    whole = Image.new("RGBA", (canvas, canvas))
    whole.alpha_composite(image, ((canvas - size) // 2,) * 2)
    return whole


def assets(folder):
    folder.mkdir()
    for scale in (100, 125, 150, 200, 400):
        for name, size, share in (
            ("StoreLogo", 50, 1),
            ("Square44x44Logo", 44, 1),
            ("Square150x150Logo", 150, 0.6),
        ):
            # Halves round up, as Windows rounds them.
            canvas = (size * scale + 50) // 100
            icon(round(canvas * share), canvas).save(folder / f"{name}.scale-{scale}.png")
    # The taskbar, Start's list and Explorer, without a plate behind it.
    for size in (16, 24, 32, 48, 64, 256):
        for form in ("", "_altform-unplated", "_altform-lightunplated"):
            icon(size).save(folder / f"Square44x44Logo.targetsize-{size}{form}.png")


def tool(name):
    """A program of the newest Windows SDK, for this computer or, on ARM, Intel ones."""
    kits = pathlib.Path(r"C:\Program Files (x86)\Windows Kits\10\bin")
    found = [path for cpu in ("x64", "arm64") for path in kits.glob(f"10.*/{cpu}/{name}.exe")]
    if not found:
        sys.exit(f"no {name}.exe in the Windows SDK")
    return max(found, key=lambda path: [int(part) for part in path.parts[-3].split(".")])


def run(*command):
    done = subprocess.run([str(part) for part in command], capture_output=True, text=True, errors="replace")
    if done.returncode:
        sys.exit(f"{done.stdout}{done.stderr}\n{pathlib.Path(command[0]).name} failed")


def check(names, placeholder, number, packages):
    """Stops unless the packages may be submitted as `number`."""
    if placeholder:
        sys.exit("packaging/windows/msix/identity.env has no identity from Partner Center yet")
    wanted = {(names["NAME"], names["PUBLISHER"], f"{number}.0", arch) for arch in ("x64", "arm64")}
    found = []
    for package in packages:
        with zipfile.ZipFile(package) as archive:
            root = xml.etree.ElementTree.fromstring(archive.read(MANIFEST))
        identity = root.find("{*}Identity")
        found.append(tuple(identity.get(key) for key in ("Name", "Publisher", "Version", "ProcessorArchitecture")))
    if packages and sorted(found) != sorted(wanted):
        sys.exit(f"the packages are {found}, not {sorted(wanted)}")


def main():
    names = identity()
    placeholder = names.pop("PLACEHOLDER") != "no"
    if sys.argv[1:2] == ["--check"]:
        if len(sys.argv) == 3:
            sys.exit("--check VERSION needs packages")
        return check(names, placeholder, "".join(sys.argv[2:3]), sys.argv[3:])

    options = argparse.ArgumentParser()
    options.add_argument("--source", type=pathlib.Path, required=True)
    options.add_argument("--out", type=pathlib.Path, required=True)
    options.add_argument("--arch", choices=("x64", "arm64"), required=True)
    options.add_argument("--layout", action="store_true")
    options = options.parse_args()

    options.out.mkdir(parents=True, exist_ok=True)
    package = options.out.resolve() / f"prev-{version()}-{options.arch}.msix"
    with tempfile.TemporaryDirectory() as scratch:
        layout = options.out.resolve() / "layout" if options.layout else pathlib.Path(scratch, "layout")
        shutil.copytree(options.source, layout)
        shutil.copy(ROOT / "LICENSE", layout)
        shutil.copy(ROOT / "docs/THIRD-PARTY.md", layout)
        (layout / MANIFEST).write_text(manifest(names, options.arch), encoding="utf-8")
        assets(layout / "Assets")
        if options.layout:
            return
        # The index that picks an icon for the screen's scale.
        config = pathlib.Path(scratch, "priconfig.xml")
        run(tool("makepri"), "createconfig", "/cf", config, "/dq", "en-US", "/o")
        # Without this, makepri splits it by scale, for bundles.
        text = config.read_text(encoding="utf-8")
        config.write_text(re.sub(r"<packaging>.*?</packaging>", "", text, flags=re.S), encoding="utf-8")
        run(tool("makepri"), "new", "/pr", layout, "/cf", config, "/mn", layout / MANIFEST,
            "/of", layout / "resources.pri", "/o")
        run(tool("makeappx"), "pack", "/d", layout, "/p", package, "/o")
    print(f"{package.name}: {package.stat().st_size // 1024} KiB, as {names['NAME']} by {names['PUBLISHER']}")


if __name__ == "__main__":
    main()
