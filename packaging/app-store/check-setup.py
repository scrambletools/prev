#!/usr/bin/env python3
"""Checks what docs/APP-STORE.md sets up: the certificates, the
provisioning profile, and the app in App Store Connect, which it only
reads. The workflow App Store runs it with the secrets in its environment.
It needs openssl, and prints no secret.
"""

import base64
import hashlib
import json
import os
import plistlib
import subprocess
import tempfile
import time
import urllib.error
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

BUNDLE = "run.prev"
failures = 0


def check(what, right, detail=""):
    global failures
    failures += not right
    print(f"{'ok  ' if right else 'FAIL'} {what}" + (f": {detail}" if detail else ""), flush=True)
    return right


def openssl(*arguments, data=None):
    return subprocess.run(["openssl", *arguments], input=data, capture_output=True)


def secret(name):
    """The file in a secret, from base64."""
    text = os.environ.get(name, "").strip()
    if not check(f"{name} is set", bool(text)):
        return None
    try:
        return base64.b64decode("".join(text.split()), validate=True)
    except ValueError:
        check(f"{name} is base64", False)
        return None


def certificate(name, kinds):
    """The certificate in a .p12, once it is one of the kinds, has its key
    and is in date."""
    data = secret(name)
    if data is None:
        return None
    with tempfile.NamedTemporaryFile() as file:
        file.write(data)
        file.flush()
        for old in ([], ["-legacy"]):
            opened = openssl("pkcs12", "-in", file.name, "-nodes", "-passin", "env:APP_STORE_P12_PASSWORD", *old)
            if opened.returncode == 0:
                break
    if not check(f"{name} opens with the password", opened.returncode == 0):
        return None
    pem = opened.stdout
    check(f"{name} has its private key", b"PRIVATE KEY" in pem)
    read = openssl("x509", "-noout", "-subject", "-enddate", "-nameopt", "multiline,utf8", data=pem)
    if not check(f"{name} has a certificate", read.returncode == 0):
        return None
    text = read.stdout.decode()
    common = next((line.split("=", 1)[1].strip() for line in text.splitlines() if "commonName" in line), "")
    check(f"{name} is the right kind", common.startswith(kinds), common)
    end = text.split("notAfter=")[1].strip()
    check(f"{name} is in date", openssl("x509", "-noout", "-checkend", "0", data=pem).returncode == 0, f"until {end}")
    certified = openssl("x509", "-noout", "-pubkey", data=pem).stdout
    held = openssl("pkey", "-pubout", data=pem).stdout
    check(f"{name}: the key is the certificate's", bool(held) and certified == held)
    return openssl("x509", "-outform", "der", data=pem).stdout


def profile(app):
    data = secret("APP_STORE_PROFILE")
    if data is None:
        return
    opened = openssl("smime", "-inform", "der", "-verify", "-noverify", data=data)
    if not check("the profile can be read", opened.returncode == 0):
        return
    inside = plistlib.loads(opened.stdout)
    allowed = inside.get("Entitlements", {})
    print(f"     named {inside.get('Name')}")
    name = allowed.get("com.apple.application-identifier", allowed.get("application-identifier", ""))
    check(f"the profile is for {BUNDLE}", name.split(".", 1)[-1] == BUNDLE, name.split(".", 1)[-1])
    check("the profile is for the Mac", "OSX" in inside.get("Platform", []), str(inside.get("Platform")))
    store = "ProvisionedDevices" not in inside and not inside.get("ProvisionsAllDevices")
    check("the profile is for the store", store)
    end = inside["ExpirationDate"].replace(tzinfo=timezone.utc)
    check("the profile is in date", end > datetime.now(timezone.utc), f"until {end:%Y-%m-%d}")
    if app:
        held = [hashlib.sha256(each).digest() for each in inside.get("DeveloperCertificates", [])]
        check("the profile holds the Apple Distribution certificate", hashlib.sha256(app).digest() in held)


def token():
    """A pass for App Store Connect's API, for ten minutes."""

    def part(data):
        return base64.urlsafe_b64encode(data).rstrip(b"=")

    now = int(time.time())
    header = {"alg": "ES256", "kid": os.environ["APPLE_API_KEY_ID"], "typ": "JWT"}
    claims = {"iss": os.environ["APPLE_API_ISSUER"], "iat": now, "exp": now + 600, "aud": "appstoreconnect-v1"}
    message = part(json.dumps(header).encode()) + b"." + part(json.dumps(claims).encode())
    with tempfile.NamedTemporaryFile() as key:
        key.write(base64.b64decode(os.environ["APPLE_API_KEY"]))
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
    if not all(os.environ.get(name) for name in ("APPLE_API_KEY", "APPLE_API_KEY_ID", "APPLE_API_ISSUER")):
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
    # Of each kind, those Apple's site has made.
    for what, path, kinds in (
        ("certificate", "certificates", ("DISTRIBUTION", "MAC_APP_DISTRIBUTION", "MAC_INSTALLER_DISTRIBUTION")),
        ("profile", "profiles", ("MAC_APP_STORE",)),
    ):
        found, problem = get(f"{path}?limit=200")
        if problem:
            print(f"??   {path} cannot be seen with this key: {problem}")
            continue
        listed = [each["attributes"] for each in found["data"]]
        for kind in kinds:
            made = [each for each in listed if each.get(f"{what}Type", each.get("profileType")) == kind]
            shown = "; ".join(f"{each['name']}, until {each['expirationDate'][:10]}" for each in made)
            print(f"{'ok  ' if made else '--  '} {what}s of type {kind}: {shown or 'none'}")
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


app = certificate("APP_STORE_APP_P12", ("Apple Distribution:", "3rd Party Mac Developer Application:"))
certificate("APP_STORE_INSTALLER_P12", ("3rd Party Mac Developer Installer:", "Mac Installer Distribution:"))
profile(app)
connect()
raise SystemExit(f"{failures} checks failed" if failures else 0)
