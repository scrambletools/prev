#!/usr/bin/env python3
"""Takes Google Play's pictures of prev on a running emulator, in the given languages of i18n/:

    packaging/android/screenshots.py APK RESULTS LANGUAGE...
"""

import re
import subprocess
import sys
import time
import xml.etree.ElementTree as xml
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
DOCUMENTS = HERE.parent / "app-store/documents"
APP = "run.prev"
REGIONS = {"he": "he-IL", "nb": "nb-NO", "zh-CN": "zh-Hans-CN", "zh-TW": "zh-Hant-TW", "en": "en-US"}
TYPES = {".pdf": "application/pdf", ".jpg": "image/jpeg", ".md": "text/markdown"}


def adb(*arguments, check=True):
    said = subprocess.run(["adb", *arguments], capture_output=True, text=True, errors="replace")
    if check and said.returncode:
        raise SystemExit(f"adb {' '.join(arguments)}: {said.stdout}{said.stderr}")
    return said.stdout


def shell(command, check=True):
    return adb("shell", command, check=check)


def words(language):
    found = {}
    for tag in ("en", language):
        lines = (ROOT / "i18n" / tag / "prev.ftl").read_text().splitlines()
        found.update(re.match(r"([a-z][\w-]*) = (.*)", line).groups() for line in lines if re.match(r"[a-z][\w-]* = .", line))
    return found


def nodes():
    for _ in range(6):
        shell("rm -f /sdcard/screen.xml; uiautomator dump /sdcard/screen.xml", check=False)
        text = adb("exec-out", "cat", "/sdcard/screen.xml", check=False)
        if text.startswith("<?xml"):
            for node in xml.fromstring(text).iter("node"):
                x1, y1, x2, y2 = map(int, re.findall(r"\d+", node.get("bounds")))
                yield {node.get("text"), node.get("content-desc")} - {""}, (x1, y1, x2, y2)
            return
        time.sleep(2)


def bare(name):
    return re.sub("[\u2066-\u2069\u200e\u200f]", "", name).strip()


def place(name):
    return next((box for names, box in nodes() if name in map(bare, names)), None)


def tap(x, y, rest=3):
    shell(f"input tap {x} {y}")
    time.sleep(rest)


def press(name):
    for _ in range(4):
        box = place(name)
        if box:
            tap((box[0] + box[2]) // 2, (box[1] + box[3]) // 2)
            return
        time.sleep(2)
    seen = sorted({bare(name) for names, _ in nodes() for name in names})
    raise LookupError(f"no {name} to tap among {seen}")


def demo(command, *values):
    shell(f"am broadcast -a com.android.systemui.demo -e command {command} {' '.join(values)}")


def tidy():
    demo("enter")
    demo("clock", "-e hhmm 1000")
    demo("battery", "-e level 100 -e plugged false")
    demo("network", "-e wifi show -e level 4 -e fully true")
    demo("network", "-e mobile hide")
    demo("notifications", "-e visible false")


def booted():
    adb("wait-for-device")
    for _ in range(120):
        if shell("getprop sys.boot_completed", check=False).strip() == "1":
            return
        time.sleep(2)
    raise SystemExit("Android did not start")


def speak(language):
    shell("setprop sys.boot_completed 0")
    shell(f"setprop persist.sys.locale {REGIONS.get(language, language)}; stop; sleep 2; start")
    time.sleep(10)
    booted()
    time.sleep(15)
    shell("settings put global sysui_demo_allowed 1")
    shell("wm dismiss-keyguard", check=False)
    tidy()


def settle():
    folder = f"/data/data/{APP}/files/.config"
    lines = 'system-accent = false\\naccent-color = \\"#757575\\"\\nauto-hide-toolbar = true\\n'
    shell(
        f"owner=$(stat -c %u:%g /data/data/{APP}); mkdir -p {folder}; printf '{lines}' > {folder}/prev.toml;"
        f" cp {folder}/prev.toml {folder}/prev-dev.toml; chown -R $owner /data/data/{APP}/files;"
        f" restorecon -R /data/data/{APP}/files; cat {folder}/prev.toml"
    )


class Scenes:
    def __init__(self, language, results):
        self.words = words(language)
        self.results = results
        results.mkdir(parents=True, exist_ok=True)

    def take(self, name):
        before = None
        for _ in range(8):
            time.sleep(2)
            picture = subprocess.run(["adb", "exec-out", "screencap", "-p"], capture_output=True, check=True).stdout
            if picture == before:
                break
            before = picture
        (self.results / f"{name}.png").write_bytes(picture)

    def give(self, name):
        shell(f"am force-stop {APP}")
        listed = shell("content query --uri content://media/external/file --projection _id:_display_name")
        number = re.findall(rf"_id=(\d+), _display_name={re.escape(name)}\s", listed)[-1]
        shell(
            f"am start -W -a android.intent.action.VIEW -t {TYPES[Path(name).suffix]} --grant-read-uri-permission"
            " --grant-write-uri-permission --grant-persistable-uri-permission"
            f" -d content://media/external/file/{number} -n {APP}/run.prev.MainActivity"
        )
        time.sleep(8)

    def press(self, key):
        press(self.words[key])

    def form(self):
        self.give("Plot-application.pdf")
        self.take("1-form")

    def report(self):
        self.give("Annual-report.pdf")
        self.take("2-report")
        self.press("pdf-markup")
        self.take("5-markup")

    def photo(self):
        shell("cmd uimode night yes")
        self.give("Evening-sail.jpg")
        self.press("image-adjust-color-tool")
        self.take("3-photo")
        shell("cmd uimode night no")

    def markdown(self):
        self.give("Planting-plan.md")
        self.take("4-markdown")
        self.press("menu-edit")
        self.take("6-markdown-editing")

    def start(self):
        shell(f"am force-stop {APP}; am start -W -n {APP}/run.prev.MainActivity")
        time.sleep(5)
        self.take("7-start")


def main():
    apk, results, languages = sys.argv[1], Path(sys.argv[2]), sys.argv[3:]
    adb("root")
    time.sleep(3)
    booted()
    adb("install", "-r", apk)
    for file in [*DOCUMENTS.glob("*.*"), *DOCUMENTS.glob("prepared/*.pdf")]:
        adb("push", str(file), f"/sdcard/Download/{file.name.replace(' ', '-')}")
    shell("content call --uri content://media --method scan_volume --arg external_primary")
    failed = False
    for language in languages:
        speak(language)
        shell(f"pm clear {APP}")
        settle()
        scenes = Scenes(language, results / language)
        for scene in (scenes.form, scenes.report, scenes.photo, scenes.markdown, scenes.start):
            try:
                scene()
            except LookupError as problem:
                print(f"{language}, {scene.__name__}: {problem}", flush=True)
                scenes.take(f"failed-{scene.__name__}")
                failed = True
        print(f"{language}: {len(list(scenes.results.glob('*.png')))} pictures", flush=True)
    sys.exit(failed)


main()
