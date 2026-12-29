#!/usr/bin/env python3
"""Checks what docs/APP-STORE.md sets up: the App Store Connect API key
and the app, which it only reads. The workflow App Store runs it with the
key in its environment.
It needs openssl, and prints no secret.
"""

import base64
import json
import os
import subprocess
import tempfile
import time
import urllib.error
import urllib.request

BUNDLE = "run.prev"
TEAM = "8EN7PJ4532"
failures = 0


def check(what, right, detail=""):
    global failures
    failures += not right
    print(f"{'ok  ' if right else 'FAIL'} {what}" + (f": {detail}" if detail else ""), flush=True)
    return right


def openssl(*arguments, data=None):
    return subprocess.run(["openssl", *arguments], input=data, capture_output=True)


def token():
    """A pass for App Store Connect's API, for ten minutes."""

    def part(data):
        return base64.urlsafe_b64encode(data).rstrip(b"=")

    now = int(time.time())
    header = {"alg": "ES256", "kid": os.environ["API_KEY_ID"], "typ": "JWT"}
    claims = {"iss": os.environ["API_ISSUER"], "iat": now, "exp": now + 600, "aud": "appstoreconnect-v1"}
    message = part(json.dumps(header).encode()) + b"." + part(json.dumps(claims).encode())
    with tempfile.NamedTemporaryFile() as key:
        text = os.environ["API_KEY"].strip()
        key.write(text.encode() + b"\n" if "PRIVATE KEY" in text else base64.b64decode(text))
        key.flush()
        der = openssl("dgst", "-sha256", "-sign", key.name, data=message).stdout
    # Two integers in DER, which the token wants as 32 bytes each.
    numbers, at = b"", 2
    for _ in range(2):
        length = der[at + 1]
        numbers += int.from_bytes(der[at + 2 : at + 2 + length], "big").to_bytes(32, "big")
        at += 2 + length
    return (message + b"." + part(numbers)).decode()


def connect():
    if not all(os.environ.get(name) for name in ("API_KEY", "API_KEY_ID", "API_ISSUER")):
        check("the App Store Connect API key is set", False)
        return
    try:
        bearer = token()
    except (ValueError, IndexError):
        check("the App Store Connect API key can be used", False)
        return

    def get(path):
        """What Apple has at path, or the reason it gives for not saying."""
        request = urllib.request.Request(
            f"https://api.appstoreconnect.apple.com/v1/{path}", headers={"Authorization": f"Bearer {bearer}"}
        )
        try:
            with urllib.request.urlopen(request, timeout=30) as answer:
                return json.load(answer), None
        except urllib.error.HTTPError as error:
            try:
                reason = json.load(error)["errors"][0]["title"]
            except (ValueError, KeyError, IndexError):
                reason = ""
            return None, f"{error.code} {reason}".strip()
        except OSError as error:
            return None, str(error)

    found, problem = get(f"bundleIds?filter[identifier]={BUNDLE}&limit=200")
    if problem:
        print(f"??   the App ID cannot be seen with this key: {problem}")
    else:
        exact = [each["attributes"] for each in found["data"] if each["attributes"]["identifier"] == BUNDLE]
        check(f"the App ID {BUNDLE} is registered", bool(exact), exact[0]["platform"] if exact else "")
        if exact:
            check(f"it belongs to the team {TEAM}", exact[0]["seedId"] == TEAM, exact[0]["seedId"])
    for path in ("certificates", "profiles"):
        found, problem = get(f"{path}?limit=200")
        if problem:
            print(f"??   {path} cannot be seen with this key: {problem}")
            continue
        kinds = [each["attributes"][path[:-1] + "Type"] for each in found["data"]]
        print(f"     {path}: " + (", ".join(f"{kinds.count(kind)} {kind}" for kind in sorted(set(kinds))) or "none"))
    found, problem = get(f"apps?filter[bundleId]={BUNDLE}")
    if problem:
        print(f"??   the app cannot be seen with this key: {problem}")
        return
    exact = [each for each in found["data"] if each["attributes"]["bundleId"] == BUNDLE]
    if not check("the app is in App Store Connect", bool(exact), exact[0]["attributes"]["name"] if exact else ""):
        return
    app = exact[0]["id"]
    found, problem = get(f"apps/{app}/appStoreVersions?limit=5")
    if problem:
        print(f"??   its versions cannot be seen: {problem}")
    else:
        versions = [each["attributes"] for each in found["data"]]
        shown = ", ".join(f"{each['versionString']} ({each['platform']}, {each['appStoreState']})" for each in versions)
        check("the app has a macOS version", any(each["platform"] == "MAC_OS" for each in versions), shown)
    for what, path in (("a price", "appPriceSchedule"), ("its countries", "appAvailabilityV2")):
        _, problem = get(f"apps/{app}/{path}")
        print(f"{'--  ' if problem else 'ok  '} the app has {what}" + (f": not yet, or not visible ({problem})" if problem else ""))


connect()
raise SystemExit(f"{failures} checks failed" if failures else 0)
