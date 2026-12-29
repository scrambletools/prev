#!/usr/bin/env python3
"""Sends a release's MSIs to the Microsoft Store as an update to prev:

  store.py VERSION PRODUCT SELLER [--submit]

PRODUCT is the app's id in Partner Center and SELLER the account's; the
access token for https://api.store.microsoft.com is read from STORE_TOKEN.
The packages the Store has keep everything but their address, such as
their languages, so the first submission, which has to be made by hand,
decides those. Without --submit nothing is changed: it shows what would be
sent. See docs/RELEASING.md.
"""

import argparse
import json
import os
import sys
import time
import urllib.error
import urllib.request

API = "https://api.store.microsoft.com/submission/v1/product"
FILES = "https://github.com/scrambletools/prev/releases/download"
# The MSIs' processors, which Partner Center names alike but for capitals.
PROCESSORS = ["arm64", "x64"]
# How often, and for how long, to ask whether the Store has taken in the
# packages, which it downloads first.
WAIT = 15
LIMIT = 30 * 60


class Store:
    def __init__(self, product, seller, token):
        self.base = f"{API}/{product}"
        self.headers = {
            "Authorization": f"Bearer {token}",
            "X-Seller-Account-Id": seller,
            "Content-Type": "application/json",
        }

    def call(self, method, path, body=None):
        """The response's data and the errors that came with it."""
        data = b"" if body is None and method == "POST" else body and json.dumps(body).encode()
        request = urllib.request.Request(self.base + path, data, self.headers, method=method)
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                answer = json.load(response)
        except urllib.error.HTTPError as error:
            sys.exit(f"{method} {path}: {error.code} {error.read().decode(errors='replace')}")
        errors = [e for e in answer.get("errors") or [] if e.get("code") != "warning"]
        if not answer.get("isSuccess"):
            sys.exit(f"{method} {path}: {json.dumps(errors)}")
        return answer.get("responseData") or {}, errors

    def wait_until_ready(self):
        end = time.monotonic() + LIMIT
        while True:
            status, errors = self.call("GET", "/status")
            if status.get("isReady"):
                return status
            # While it takes packages in, it reports them as not ready.
            fatal = [e for e in errors if e.get("target") != "packages" or e.get("code") == "packageuploaderror"]
            if fatal:
                sys.exit(f"The Store refused the submission: {json.dumps(fatal)}")
            if time.monotonic() > end:
                sys.exit(f"The Store was not ready after {LIMIT // 60} minutes: {json.dumps(errors)}")
            time.sleep(WAIT)


def updated(packages, version):
    """The Store's packages, with the addresses of a version's MSIs."""
    found = sorted(a.lower() for package in packages for a in package.get("architectures") or [])
    if found != PROCESSORS:
        sys.exit(f"The Store has packages for {found or 'no processors'}, not one each for {PROCESSORS}")
    out = []
    for package in packages:
        arch = package["architectures"][0].lower()
        # The Store gives replaced packages new ids.
        package = {key: value for key, value in package.items() if key != "packageId" and value is not None}
        package["packageUrl"] = f"{FILES}/v{version}/prev-{version}-{arch}.msi"
        out.append(package)
    return out


def main(argv):
    parser = argparse.ArgumentParser()
    parser.add_argument("version")
    parser.add_argument("product")
    parser.add_argument("seller")
    parser.add_argument("--submit", action="store_true")
    args = parser.parse_args(argv)
    store = Store(args.product, args.seller, os.environ["STORE_TOKEN"])

    status, _ = store.call("GET", "/status")
    if status.get("ongoingSubmissionId"):
        sys.exit("The Store is still working on an earlier submission; run this again once it is through")
    current = store.call("GET", "/packages")[0].get("packages") or []
    packages = updated(current, args.version)
    print(json.dumps(packages, indent=2))
    if [p["packageUrl"] for p in packages] == [p.get("packageUrl") for p in current]:
        sys.exit(f"The Store already has {args.version}")
    if not args.submit:
        print("Nothing was sent.")
        return
    store.call("PUT", "/packages", {"packages": packages})
    store.call("POST", "/packages/commit")
    store.wait_until_ready()
    submission, errors = store.call("POST", "/submit")
    name = submission.get("submissionId") or submission.get("ongoingSubmissionId")
    if not name:
        sys.exit(f"The Store took no submission: {json.dumps(errors)}")
    print(f"Submitted {args.version} for certification as {name}")


if __name__ == "__main__":
    main(sys.argv[1:])
