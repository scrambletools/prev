"""App Store Connect's API, for the scripts beside this one. It needs
openssl, and a key in API_KEY (the text of its .p8 file, or that in
base64), API_KEY_ID and API_ISSUER.
"""

import base64
import json
import os
import subprocess
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

APP = dict(
    line.split("=", 1) for line in Path(__file__).with_name("app.env").read_text().splitlines() if line[:1] not in ("", "#")
)
BUNDLE, TEAM = APP["BUNDLE"], APP["TEAM"]
SERVER = "https://api.appstoreconnect.apple.com"


class Refused(Exception):
    """Apple said no, or could not be reached."""


def token():
    """A pass for the API, for ten minutes."""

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
        der = subprocess.run(
            ["openssl", "dgst", "-sha256", "-sign", key.name], input=message, capture_output=True
        ).stdout
    if not der:
        raise Refused("the API key cannot be used")
    # Two integers in DER, which the token wants as 32 bytes each.
    numbers, at = b"", 2
    for _ in range(2):
        length = der[at + 1]
        numbers += int.from_bytes(der[at + 2 : at + 2 + length], "big").to_bytes(32, "big")
        at += 2 + length
    return (message + b"." + part(numbers)).decode()


def call(method, path, body=None):
    """Asks for path, such as "apps", and returns what Apple answers."""
    request = urllib.request.Request(
        f"{SERVER}/v1/{path}",
        method=method,
        data=json.dumps(body).encode() if body else None,
        headers={"Authorization": f"Bearer {token()}", "Content-Type": "application/json"},
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as answer:
            text = answer.read()
            return json.loads(text) if text else {}
    except urllib.error.HTTPError as error:
        try:
            reasons = "; ".join(each.get("detail") or each["title"] for each in json.load(error)["errors"])
        except (ValueError, KeyError):
            reasons = ""
        raise Refused(f"{error.code} {reasons}".strip()) from None
    except OSError as error:
        raise Refused(str(error)) from None


def get(path):
    return call("GET", path)
