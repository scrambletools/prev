#!/usr/bin/env python3
"""Submits an uploaded build to the Mac App Store as an update.

    packaging/app-store/submit.py VERSION BUILD
    packaging/app-store/submit.py --notes VERSION

It waits until Apple has processed the build, makes the version in App
Store Connect with the release's summary from the AppStream metadata as
What's New, answers the question on encryption as for the version people
have now, and submits it for review. It never puts a version out: Apple
holds an approved one until somebody presses Release This Version in App
Store Connect.
The first version is submitted by hand, as only that settles the answers
an update keeps. Everything is safe to do again after a failure.

--notes only shows What's New, and fails when there is none. The API key
is connect.py's.
"""

import re
import sys
import time
import xml.etree.ElementTree as xml
from pathlib import Path

from connect import APP, BUNDLE, Refused, call, get

RELEASED = {"READY_FOR_DISTRIBUTION", "READY_FOR_SALE", "REPLACED_WITH_NEW_VERSION"}
EDITABLE = {"PREPARE_FOR_SUBMISSION", "DEVELOPER_REJECTED", "REJECTED", "METADATA_REJECTED", "INVALID_BINARY"}
SUBMITTED = {"WAITING_FOR_REVIEW", "IN_REVIEW", "ACCEPTED", "PENDING_APPLE_RELEASE", "PROCESSING_FOR_DISTRIBUTION"}
# Apple refuses text about other systems, and the store's prev has no updater.
ELSEWHERE = re.compile(
    r"\b(Check for Updates|Raspberry|Linux|Windows|Wayland|X11|Hyprland|Omarchy|Flatpak|AppImage|Arch|Debian|MSI|winget)\b"
)
WAIT = 60


def notes(version):
    """What the AppStream metadata says of version, for a Mac."""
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


def state(version):
    attributes = version["attributes"]
    return attributes.get("appVersionState") or attributes.get("appStoreState")


def link(kind, one):
    return {"data": {"type": kind, "id": one}}


def processed(app, version, build):
    """The build, once Apple has gone through it, which takes minutes."""
    for _ in range(90):
        found = get(
            f"builds?filter[app]={app}&filter[version]={build}&filter[preReleaseVersion.version]={version}"
            "&filter[preReleaseVersion.platform]=MAC_OS"
        )["data"]
        status = found[0]["attributes"]["processingState"] if found else "not there yet"
        print(f"build {build}: {status}", flush=True)
        if status == "VALID":
            return found[0]
        if status in ("FAILED", "INVALID"):
            raise SystemExit("Apple refused the build; it has sent a mail saying why")
        time.sleep(WAIT)
    raise SystemExit("Apple has not processed the build in time; run this job again later")


def declare(build, released):
    """Answers the question on encryption as for the released version."""
    if build["attributes"].get("usesNonExemptEncryption") is not None:
        return
    before = get(f"appStoreVersions/{released['id']}/build")["data"]
    answer = before["attributes"].get("usesNonExemptEncryption")
    if answer is None:
        raise SystemExit("the released version has no answer on encryption; give this build's by hand")
    one = build["id"]
    call("PATCH", f"builds/{one}", {"data": {"type": "builds", "id": one, "attributes": {"usesNonExemptEncryption": answer}}})
    if answer:
        declaration = get(f"builds/{before['id']}/appEncryptionDeclaration").get("data")
        if declaration:
            call(
                "PATCH",
                f"builds/{one}/relationships/appEncryptionDeclaration",
                link("appEncryptionDeclarations", declaration["id"]),
            )


def submit(version, build):
    news = notes(version)
    app = next(each["id"] for each in get(f"apps?filter[bundleId]={BUNDLE}")["data"] if each["attributes"]["bundleId"] == BUNDLE)
    versions = get(f"apps/{app}/appStoreVersions?filter[platform]=MAC_OS&limit=200")["data"]
    released = next((each for each in versions if state(each) in RELEASED), None)
    if not released:
        raise SystemExit("no version is in the store yet; submit the first one by hand in App Store Connect")
    this = next((each for each in versions if each["attributes"]["versionString"] == version), None)
    if this and state(this) in RELEASED | SUBMITTED:
        print(f"{version} is submitted already: {state(this)}")
        return
    other = next((each for each in versions if each is not this and state(each) not in RELEASED), None)
    if other and state(other) not in EDITABLE:
        raise SystemExit(f"{other['attributes']['versionString']} is still {state(other)}; run this job again after it")

    ready = processed(app, version, build)
    declare(ready, released)

    attributes = {"versionString": version, "releaseType": "MANUAL"}
    this = this or other
    if this:
        body = {"type": "appStoreVersions", "id": this["id"], "attributes": attributes}
        call("PATCH", f"appStoreVersions/{this['id']}", {"data": body})
    else:
        body = {
            "type": "appStoreVersions",
            "attributes": attributes | {"platform": "MAC_OS"},
            "relationships": {"app": link("apps", app)},
        }
        this = call("POST", "appStoreVersions", {"data": body})["data"]
    one = this["id"]
    # People get a version only once it is released by hand.
    if get(f"appStoreVersions/{one}")["data"]["attributes"].get("releaseType") != "MANUAL":
        raise SystemExit("App Store Connect would release this version by itself, so it was not submitted")
    for each in get(f"appStoreVersions/{one}/appStoreVersionLocalizations")["data"]:
        body = {"type": "appStoreVersionLocalizations", "id": each["id"], "attributes": {"whatsNew": news}}
        call("PATCH", f"appStoreVersionLocalizations/{each['id']}", {"data": body})
    call("PATCH", f"appStoreVersions/{one}/relationships/build", link("builds", ready["id"]))

    waiting = get(f"reviewSubmissions?filter[app]={app}&filter[platform]=MAC_OS&filter[state]=READY_FOR_REVIEW")["data"]
    if waiting:
        review = waiting[0]["id"]
    else:
        body = {
            "type": "reviewSubmissions",
            "attributes": {"platform": "MAC_OS"},
            "relationships": {"app": link("apps", app)},
        }
        review = call("POST", "reviewSubmissions", {"data": body})["data"]["id"]
    items = get(f"reviewSubmissions/{review}/items?include=appStoreVersion")["data"]
    held = [(each["relationships"].get("appStoreVersion", {}).get("data") or {}).get("id") for each in items]
    if any(each != one for each in held):
        raise SystemExit("something else waits to be submitted in App Store Connect; submit or remove it there first")
    if not held:
        body = {
            "type": "reviewSubmissionItems",
            "relationships": {"reviewSubmission": link("reviewSubmissions", review), "appStoreVersion": link("appStoreVersions", one)},
        }
        call("POST", "reviewSubmissionItems", {"data": body})
    body = {"type": "reviewSubmissions", "id": review, "attributes": {"submitted": True}}
    call("PATCH", f"reviewSubmissions/{review}", {"data": body})
    print(f"submitted {version} ({build}) for review")


if __name__ == "__main__":
    try:
        match sys.argv[1:]:
            case ["--notes", version]:
                print(notes(version))
            case [version, build]:
                submit(version, build)
            case _:
                raise SystemExit(__doc__)
    except Refused as problem:
        raise SystemExit(f"App Store Connect: {problem}") from None
