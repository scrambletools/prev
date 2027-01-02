#!/usr/bin/env python3
"""Takes Google Play's pictures of prev on a running emulator, in the given languages of i18n/:

    packaging/android/screenshots.py APK RESULTS LANGUAGE...
"""

import re
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as xml
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
DOCUMENTS = HERE.parent / "app-store/documents"
APP = "run.prev"
REGIONS = {"he": "he-IL", "nb": "nb-NO", "zh-CN": "zh-Hans-CN", "zh-TW": "zh-Hant-TW", "en": "en-US"}
PHOTO = {"image-contrast": 0.56, "image-saturation": 0.6, "image-temperature": 0.57}
TYPES = {".pdf": "application/pdf", ".jpg": "image/jpeg", ".md": "text/markdown"}


def adb(*arguments, check=True):
    said = subprocess.run(["adb", *arguments], capture_output=True, text=True, errors="replace")
    if check and said.returncode:
        raise SystemExit(f"adb {' '.join(arguments)}: {said.stdout}{said.stderr}")
    return said.stdout


def shell(command, check=True):
    return adb("shell", command, check=check)


class Device:
    """Whom Android's files and apps belong to, and whether it is a computer."""

    def __init__(self):
        self.desktop = "android.hardware.type.pc" in shell("pm list features")
        self.user = int(shell("am get-current-user"))
        self.downloads = f"/data/media/{self.user}/Download"
        self.data = f"/data/user/{self.user}/{APP}"
        self.density = int(re.findall(r"\d+", shell("wm density"))[-1])
        self.width, self.height = map(int, re.findall(r"\d+", shell("wm size"))[-2:])
        self.wide = min(self.width, self.height) * 160 // self.density >= 700
        self.pointer = "input mouse tap" if self.desktop else "input tap"

    def start(self, *arguments):
        shell(f"su {self.user * 100000 + 2000} am start --user {self.user} -W {' '.join(arguments)} -n {APP}/run.prev.MainActivity")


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
            shown = list(xml.fromstring(text).iter("node"))
            wait = next((node for node in shown if node.get("resource-id") == "android:id/aerr_wait"), None)
            if wait is not None:
                x1, y1, x2, y2 = map(int, re.findall(r"\d+", wait.get("bounds")))
                tap((x1 + x2) // 2, (y1 + y2) // 2, 10)
                continue
            for node in shown:
                x1, y1, x2, y2 = map(int, re.findall(r"\d+", node.get("bounds")))
                yield {node.get("text"), node.get("content-desc")} - {""}, (x1, y1, x2, y2)
            return
        time.sleep(2)


def window():
    """Where prev's window is, or None while it has none."""
    found = re.search(rf"{APP}/\S+ bounds=\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\].*visible=true", shell("am stack list"))
    return found and tuple(map(int, found.groups()))


def bare(name):
    return re.sub("[\u2066-\u2069\u200e\u200f]", "", name).strip()


def place(name):
    shown = [(bare(shown), box) for names, box in nodes() for shown in names]
    return next((box for shown, box in shown if shown == name), None) or next(
        (box for shown, box in shown if shown.startswith(f"{name} (")), None
    )


def tap(x, y, rest=3):
    shell(f"{device.pointer} {x} {y}")
    time.sleep(rest)


def press(name):
    for _ in range(12 if device.desktop else 4):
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
    demo("exit")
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
    tag = REGIONS.get(language, language)
    now = shell("getprop persist.sys.locale").strip() or shell("getprop ro.product.locale").strip()
    if tag != now:
        shell("setprop sys.boot_completed 0")
        shell(f"setprop persist.sys.locale {tag}; stop; sleep 2; start")
        time.sleep(10)
        booted()
        time.sleep(15)
        shell("wm dismiss-keyguard", check=False)
    # Without the dialogs Android ends an app that is slow to answer, and prev is slow on a large screen here.
    shell(f"settings put global sysui_demo_allowed 1; settings put global hide_error_dialogs {int(not device.desktop)}")
    # Android looks at that setting only when its configuration changes.
    for night in ("yes", "no"):
        shell(f"cmd uimode night {night}")
        time.sleep(5)


def settle(more=""):
    folder = f"{device.data}/files/.config"
    with tempfile.NamedTemporaryFile("w", suffix=".toml") as file:
        file.write('system-accent = false\naccent-color = "#757575"\nauto-hide-toolbar = true\n' + more)
        file.flush()
        adb("push", file.name, "/data/local/tmp/prev.toml")
    shell(
        f"owner=$(stat -c %u:%g {device.data}); mkdir -p {folder};"
        f" for name in prev prev-dev; do cat /data/local/tmp/prev.toml > {folder}/$name.toml; done;"
        f" chown -R $owner {device.data}/files; chcon -R $(stat -c %C {device.data}) {device.data}/files"
    )


class Scenes:
    def __init__(self, language, results):
        self.words = words(language)
        self.results = results
        results.mkdir(parents=True, exist_ok=True)

    def take(self, name, drawn=0.005):
        """Waits for a screen that is steady and not blank, which takes few bytes for its pixels."""
        before = None
        for _ in range(30 if drawn else 1):
            time.sleep(2)
            if before is None or device.desktop:
                list(nodes())
            picture = subprocess.run(["adb", "exec-out", "screencap", "-p"], capture_output=True, check=True).stdout
            full = len(picture) > device.width * device.height * drawn and not (drawn and device.desktop and not window())
            if full and picture == before:
                break
            before = picture
        if not full:
            raise LookupError(f"{name} stayed blank")
        (self.results / f"{name}.png").write_bytes(picture)

    def give(self, name):
        shell(f"am force-stop {APP}")
        for _ in range(20):
            listed = shell(f"content query --user {device.user} --uri content://media/external/file --projection _id:_display_name")
            found = re.findall(rf"_id=(\d+), _display_name={re.escape(name)}\s", listed)
            if found:
                break
            time.sleep(5)
        number = found[-1]
        if device.desktop:
            shell("settings put global auto_time 0; date 010910002027.00; logcat -c")
            time.sleep(3)
        for _ in range(4 if device.desktop else 1):
            device.start(
                f"-a android.intent.action.VIEW -t {TYPES[Path(name).suffix]} --grant-read-uri-permission",
                "--grant-write-uri-permission --grant-persistable-uri-permission",
                f"-d content://media/external/file/{number}",
            )
            time.sleep(8)
            if window():
                break
        tidy()
        self.fill()

    def fill(self):
        """A computer's window takes the whole screen, with the mouse over it so that the toolbar stays."""
        if device.desktop:
            for _ in range(5):
                box = window()
                if not box:
                    raise LookupError("prev has no window")
                tap((box[0] + box[2]) // 2, box[1] + 16 * device.density // 160)
                if box[2] - box[0] > device.width * 95 // 100:
                    break
                shell("input keycombination 117 70")
                for _ in range(12):
                    time.sleep(3)
                    list(nodes())
                    if window() != box:
                        break
            tap(device.width // 2, device.height * 92 // 100)

    def wheel(self, notches, across=0.5):
        """Scrolls a computer's page up, or down with a number below zero."""
        for _ in range(abs(notches)):
            shell(f"input mouse scroll {round(device.width * across)} {device.height // 2} --axis VSCROLL,{1 if notches > 0 else -1}")
            time.sleep(0.5)

    def slide(self, key, share):
        """Puts the slider under a name at a share of its width."""
        for _ in range(12):
            seen = [(names, box) for names, box in nodes()]
            named = [box for names, box in seen if self.words[key] in map(bare, names)]
            if named:
                break
            time.sleep(2)
        else:
            raise LookupError(f"no {self.words[key]} to slide")
        x1, y1, _, y2 = named[0]
        right = max(
            box[2] for names, box in seen for name in names if re.fullmatch(r"[+\-−]?\d+[.,]\d+", bare(name)) and box[1] < y2 and box[3] > y1
        )
        tap(round(x1 + (right - x1) * share), (y1 + y2) // 2 + 30 * device.density // 160)

    def press(self, key):
        press(self.words[key])

    def form(self):
        self.give("Plot-application.pdf")
        if device.desktop:
            self.wheel(-16)
        self.take("1-form")

    def read(self):
        self.give("Garden-report.pdf")
        if device.desktop:
            press("A letter to our members")
            self.split("Plot-application.pdf")
            self.wheel(2, across=0.33)
            self.wheel(-6, across=0.75)
            self.take("2-read")
            return
        if device.wide:
            self.press("app-toolbar-more")
            self.press("pdf-tab-pages")
        else:
            self.pages(1)
        self.take("2-read")

    def markup(self):
        self.give("Annual-report.pdf")
        self.press("pdf-markup")
        if device.desktop:
            tap(device.width * 95 // 100, device.height // 2)
        self.take("5-markup")

    def dark(self):
        shell(f"am force-stop {APP}; cmd uimode night yes")
        settle('appearance = "dark"\npage-colors = "dark"\n')
        self.give("Garden-report.pdf")
        if device.desktop:
            press("The harvest")
            self.wheel(2)
        else:
            self.pages(2)
        self.take("6-dark")
        shell(f"am force-stop {APP}; cmd uimode night no")
        settle()

    def split(self, other):
        shell("input keycombination 113 48")
        time.sleep(4)
        press(other)
        shell("input keycombination 113 73")
        time.sleep(4)

    def pages(self, count):
        """Goes on by pages as wide as the screen, without a fling."""
        left = round(count * device.width * 792 / 612)
        x, low, high = device.width * 2 // 3, device.height * 4 // 5, device.height // 4
        while left > 0:
            far = min(left, low - high)
            moves = "".join(f"input motionevent MOVE {x} {low - far * step // 8}; " for step in range(1, 9))
            shell(f"input motionevent DOWN {x} {low}; {moves}sleep 0.5; input motionevent UP {x} {low - far}")
            left -= far

    def photo(self):
        shell("cmd uimode night yes")
        self.give("Evening-sail.jpg")
        self.press("image-adjust-color-tool")
        for key, share in PHOTO.items():
            self.slide(key, share)
        self.take("3-photo", drawn=0.05 if device.desktop else 0.005)
        shell("cmd uimode night no")

    def markdown(self):
        self.give("Planting-plan.md")
        if device.desktop:
            for _ in range(3):
                self.press("markdown-larger-text")
            tap(device.width * 97 // 100, device.height // 2)
        self.take("4-markdown")


def main():
    global device
    apk, results, languages = sys.argv[1], Path(sys.argv[2]), sys.argv[3:]
    for _ in range(10):
        booted()
        adb("root", check=False)
        time.sleep(5)
        if shell("id -u", check=False).strip() == "0":
            break
    for _ in range(30):
        if shell("settings get global device_name", check=False).strip():
            break
        time.sleep(5)
    device = Device()
    print(f"user {device.user}, {'a computer' if device.desktop else 'a phone or tablet'}", flush=True)
    adb("install", "-r", apk)
    picture = [] if device.desktop else [DOCUMENTS / "prepared" / ("tablet" if device.wide else "phone") / "Evening sail.jpg"]
    shell(f"mkdir -p {device.downloads}")
    for file in [*DOCUMENTS.glob("*.*"), *DOCUMENTS.glob("prepared/*.pdf"), *picture]:
        adb("push", str(file), f"{device.downloads}/{file.name.replace(' ', '-')}")
    adb("push", str(DOCUMENTS / "Annual report.pdf"), f"{device.downloads}/Garden-report.pdf")
    shell(f"chown -R media_rw:media_rw {device.downloads}; chmod 664 {device.downloads}/*")
    shell(f"content call --user {device.user} --uri content://media --method scan_volume --arg external_primary")
    failed = False
    for language in languages:
        speak(language)
        shell(f"pm clear --user {device.user} {APP}")
        settle()
        scenes = Scenes(language, results / language)
        for scene in (scenes.form, scenes.read, scenes.photo, scenes.markdown, scenes.markup, scenes.dark):
            for left in (2, 1, 0):
                try:
                    shell("cmd uimode night no")
                    settle()
                    scene()
                    break
                except LookupError as problem:
                    print(f"{language}, {scene.__name__}: {problem}", flush=True)
                    said = shell("logcat -d -b main,system,crash | grep -E 'FATAL|panicked|Killing|Force|died|ANR|WIN DEATH' | tail -12", check=False)
                    print(said, flush=True)
                    if not left:
                        scenes.take(f"failed-{scene.__name__}", drawn=0)
                        failed = True
        print(f"{language}: {len(list(scenes.results.glob('*.png')))} pictures", flush=True)
    sys.exit(failed)


main()
