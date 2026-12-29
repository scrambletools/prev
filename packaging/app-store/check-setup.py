#!/usr/bin/env python3
"""Checks what docs/APP-STORE.md sets up: the App Store Connect API key
and the app, which it only reads. The workflow App Store runs it with the
key in its environment.
"""

from connect import BUNDLE, TEAM, Refused, get, token

failures = 0


def check(what, right, detail=""):
    global failures
    failures += not right
    print(f"{'ok  ' if right else 'FAIL'} {what}" + (f": {detail}" if detail else ""), flush=True)
    return right


def look(what, path):
    """What Apple has at path, or None where the key may not see it."""
    try:
        return get(path)["data"]
    except Refused as problem:
        print(f"??   {what} cannot be seen with this key: {problem}")
        return None


def main():
    try:
        token()
    except (KeyError, ValueError, IndexError, Refused):
        check("the App Store Connect API key can be used", False)
        return
    found = look("the App ID", f"bundleIds?filter[identifier]={BUNDLE}&limit=200")
    if found is not None:
        exact = [each["attributes"] for each in found if each["attributes"]["identifier"] == BUNDLE]
        if check(f"the App ID {BUNDLE} is registered", bool(exact), exact[0]["platform"] if exact else ""):
            check(f"it belongs to the team {TEAM}", exact[0]["seedId"] == TEAM, exact[0]["seedId"])
    for kind in ("certificate", "profile"):
        found = look(f"{kind}s", f"{kind}s?limit=200")
        if found is not None:
            types = [each["attributes"][f"{kind}Type"] for each in found]
            print(f"     {kind}s: " + (", ".join(f"{types.count(one)} {one}" for one in sorted(set(types))) or "none"))
    found = look("the app", f"apps?filter[bundleId]={BUNDLE}")
    if found is None:
        return
    exact = [each for each in found if each["attributes"]["bundleId"] == BUNDLE]
    if not check("the app is in App Store Connect", bool(exact), exact[0]["attributes"]["name"] if exact else ""):
        return
    app = exact[0]["id"]
    versions = look("its versions", f"apps/{app}/appStoreVersions?limit=5")
    if versions is not None:
        versions = [each["attributes"] for each in versions]
        shown = ", ".join(f"{each['versionString']} ({each['platform']}, {each['appStoreState']})" for each in versions)
        check("the app has a macOS version", any(each["platform"] == "MAC_OS" for each in versions), shown)
    for what, path in (("its price", "appPriceSchedule"), ("its countries", "appAvailabilityV2")):
        if look(what, f"apps/{app}/{path}") is not None:
            print(f"ok   the app has {what}")


main()
raise SystemExit(f"{failures} checks failed" if failures else 0)
