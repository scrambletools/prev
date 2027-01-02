# Releasing prev

Everything a release ships is built from this repository:

| Path | What |
|---|---|
| `data/run.prev.desktop` | Desktop entry |
| `data/run.prev.metainfo.xml` | AppStream metadata, with the release history |
| `data/icons/hicolor/` | App icon: the SVG and PNGs made from it |
| `docs/prev.1` | Man page |
| `docs/THIRD-PARTY.md` | Bundled components and their licenses, from `scripts/third-party.py` |
| `packaging/licenses/` | License texts of crates published without one, for the `THIRD-PARTY-LICENSES.txt` that `scripts/third-party.py --texts` writes into each package |
| `scripts/dist-install.sh` | Installs a build and the files above into a system layout; every package uses it |
| `packaging/arch/` | Recipes to build prev on Arch: `prev` (release tarball) and `prev-git` |
| `packaging/nfpm.yaml` | Debian, RPM and Arch packages, made with nfpm |
| `scripts/cross-setup.sh` | Prepares Ubuntu to cross-compile for RISC-V |
| `packaging/appimage/build.sh` | The AppImage |
| `packaging/flatpak/` | Flatpak manifest and the crate sources it builds from |
| `packaging/windows/` | Windows MSI (WiX 5) and zip, made by `build.ps1`; `check-dlls.py`, which copies in the Visual C++ runtime prev.exe and heif.dll load and fails if they load any other DLL that neither ships nor comes with Windows; `install-test.ps1`; `vcpkg/`, the pinned, decode-only `heif.dll` (move its baseline to update libheif, libde265 and aom) |
| `packaging/macos/bundle.sh` | prev.app and its disk image, with an Info.plist for the file types it opens, for Apple Silicon or, with `--arch x86_64`, Intel Macs |
| `packaging/macos/bundle.sh --app-store`, `.github/workflows/app-store.yml` | The Mac App Store's prev ([APP-STORE.md](APP-STORE.md)) |
| `scripts/fetch-raw-samples.sh` | Photos from several makes of camera, which CI opens on Linux and macOS |
| `scripts/fetch-pdfium.sh`, `scripts/unpack-pdfium.sh` | The pinned PDFium every package carries. To update it, change the release and checksums there, in both PKGBUILDs and in the Flatpak manifest, and take RISC-V's from the pypdfium2 release on PyPI with the closest PDFium (`pypdfium2_raw/version.json` in its wheel has the number), then run the tests and the render regression |
| `.github/workflows/release.yml` | Builds all of them for a tag and drafts the GitHub release |
| `.github/workflows/install-test.yml`, `scripts/install-test.sh` | Installs each package on a clean system and starts prev: the MSI and zip in a Windows Server container without the Visual C++ Redistributable, on Windows 11 on ARM on GitHub's runner itself, the .deb, .rpm, Arch package, AppImage, tarball and Flatpak in containers of the distributions they are for (RISC-V emulated), the disk images on macOS, the Intel one under Rosetta, checking that they link nothing outside the app and the system |

A release covers these systems and processors:

| System | Processors | Packages | Built | Installed and started before a release |
|---|---|---|---|---|
| Windows 10 and 11 | x64, ARM64 | .msi, .zip | on each processor | on each processor |
| macOS 13 or later | Apple Silicon, Intel | .dmg | on Apple Silicon | Apple Silicon; Intel under Rosetta |
| Debian and Ubuntu | x86_64, ARM64, RISC-V | .deb | on x86_64 and ARM64; RISC-V cross-compiled | on x86_64 and ARM64; RISC-V emulated |
| Fedora | x86_64, ARM64, RISC-V | .rpm | the same | the same |
| Arch | x86_64, ARM64, RISC-V | .pkg.tar.zst, PKGBUILD | the same; the PKGBUILD is not built | on x86_64 and ARM64; RISC-V not installed |
| Any Linux | x86_64, ARM64, RISC-V | .tar.gz | the same | on x86_64; RISC-V emulated; ARM64 not installed |
| Any Linux | x86_64, ARM64 | AppImage, Flatpak | on each processor | on each processor |

One .deb serves Debian and Ubuntu, from Ubuntu 22.04 and Debian 12 on, so
neither has one of its own. The ARM64 packages are also the Raspberry
Pi's: see [Raspberry Pi](#raspberry-pi). There is no AppImage for RISC-V,
as AppImage has no runtime for it, and no Flatpak, as Flathub has no
Freedesktop runtime for it. The RISC-V job also runs `prev-pdf`'s tests
emulated, as its PDFium is not the others'. No package has been tried on a
RISC-V computer. Fedora for RISC-V and Arch for ARM have only unofficial
containers, so a failed install there does not stop a release.

Linux packages are built on GitHub's runners, not our own server: a trial
with 2.6.0 made the same packages there in 6 to 7 minutes each, one after
another, where GitHub takes 5 to 6 minutes for all of them side by side
and costs nothing for a public repository.

Both macOS disk images are built on Apple Silicon: `prev-X.Y.Z-arm64.dmg`, and `prev-X.Y.Z-x86_64.dmg` for
Intel Macs, cross-compiled and started under Rosetta.

Packages are built with `PREV_PRODUCTION=1`, which makes the installed
copy: settings in `prev.toml` (`~/.config` on Linux, `%APPDATA%\prev` on
Windows, `~/Library/Application Support/prev` on macOS), data under
`prev`, app id `run.prev`, prev.run reversed (`run.prev.Prev` for the
Flatpak, whose ids take three parts).
Builds without it are development builds.

## Steps

1. Update the version in `Cargo.toml` (the workspace version) and run
   `cargo check` so `Cargo.lock` follows; update `pkgver` in
   `packaging/arch/prev/PKGBUILD`, the version and date in `docs/prev.1`,
   and add a `<release>` to the metainfo.
2. Write the version's section in `CHANGELOG.md`; the release notes are
   taken from it.
3. After dependency changes, regenerate `docs/THIRD-PARTY.md` with
   `python3 scripts/third-party.py` and `packaging/flatpak/cargo-sources.json`
   with flatpak-builder-tools' `flatpak-cargo-generator.py Cargo.lock`.
   `scripts/check-cargo-sources.py`, also run in CI, fails when the
   Flatpak's list is missing a crate.
4. Try the packaging without releasing: run the Release workflow by hand
   (Actions, Release, Run workflow), which builds every package as an
   artifact and runs the install test on them, or with "Packages to
   build" only one system's, such as `gh workflow run release.yml -f
   only=macos`. The install test runs again before a tag's release is
   drafted, and a package that does not install and start on a clean
   system stops it; to test a published release's files, run
   `gh workflow run install-test.yml -f release=vX.Y.Z`.
5. Tag and push: `git tag vX.Y.Z && git push origin vX.Y.Z`. The workflow
   checks that the tag matches `Cargo.toml`, builds the packages and
   drafts a release with them, `SHA256SUMS`, and a `PKGBUILD` with the
   source checksum filled in, beside its `prev.install`. Check the draft, and
   leave it a draft. Only prev's owner publishes it, with the Publish button
   on Scramble Tools' admin site and their code; a yes in a chat is not
   enough. Until that button works, no release is published.

   Finish the draft first ([Finishing the draft](#finishing-the-draft)).

   The button publishes with a person's token, which should start
   `.github/workflows/site.yml`. Check that it did with the first release
   published this way, as GitHub starts no workflow for a release published
   with a workflow's own token; if not, run it by hand. It rebuilds prev.run,
   whose pages show the latest release's number and whose download table
   lists its files: a row for each kind of package it has, and a row with
   none left out. A new kind needs a row in `site/index.html` and a pattern in
   `scripts/site-i18n.py`.
   The pages and the README need a change only for what the files' names
   don't say, such as a new macOS minimum or a new kind of package.

   Never replace, add or remove a file of a published release: winget,
   Homebrew, Omarchy and prev's updater check the files' checksums. Put a
   mistake right in a new version.
6. Every release also goes to the stores. Publishing is enough for prev.run's
   downloads and Homebrew, and for Omarchy once it has prev. winget and the app
   stores are sent through the publishing repository (see
   [Sending to the stores](#sending-to-the-stores)). Check that each has it.
7. The Flatpak is offered only as `prev-x86_64.flatpak` and
   `prev-aarch64.flatpak` on the release; prev is not published on
   Flathub.

## Finishing the draft

This has not been done with a real release yet.

1. Tell the policy project when you tag. It uploads no newer test build to
   Google Play until the release is out. Wait for the Release run on the
   version's tag to succeed. The draft then has every file but the Android
   one, and `SHA256SUMS`.
2. Run the workflow Google Play package on the tag,
   `gh workflow run google-play.yml --ref vX.Y.Z`. The run's number is the
   bundle's version code, so it is higher than every earlier test build's.
   The signed bundle is kept for 30 days. Never rebuild it or re-run that
   run once it has passed: Google Play needs this same bundle again for the
   release, and refuses another with a version code it has had.
3. Send the policy project the version and both runs, Release and Google Play
   package. It uploads the bundle to Google Play's internal testing, and that
   upload's run keeps the APK that Google signed as `android-apk` for 7 days.
4. Add that APK to the draft as `prev-X.Y.Z-android.apk`, and its line to
   `SHA256SUMS`, leaving the other lines as they are. `update.json` and its
   signature stay as they are: they name only the files prev updates itself
   with, and neither they nor the updater read `SHA256SUMS`.
5. Tell the policy project that the APK is in. It checks that the Release run
   succeeded and that the draft has every file, and marks the draft
   ready for the button. From then on nothing in the draft may change, its
   text included.

## Sending to the stores

Nothing in this repository uploads or submits to a store, not even for
internal testing. The workflows here build, sign and test, and keep what the
stores take as artifacts. Scramble Tools' publishing repository,
`scrambletools/publishing`, takes them from the run on the version's tag,
uploads them, and submits them once prev's owner approves that version
there. Its README has the steps.

What needs the owner's yes:

- **Publishing a release here** takes the Publish button on the admin site
  (step 5), with the same code as every other publishing decision there.
- **Test builds** that pass the publishing repository's check go to internal
  testers without a new one. A Google Play build is the exception when
  changes to the listing wait in the Play Console and would go into review
  with it: that build needs a yes first.
- **Store review and winget** need the owner's code, given in the publishing
  repository for that version.
- **Going live** after a store's review needs another yes. Google Play puts an
  app's first version out as soon as it passes, so there that yes comes
  before the review.

| Store | What it takes from here |
|---|---|
| Mac App Store | `app-store-package`, of the workflow App Store |
| iPhone and iPad | `app-store-package-ios`, of the workflow iOS trial, so far only for internal testers |
| Google Play | `google-play-package`, of the workflow Google Play package, run by hand: on main for internal testers, on the version's tag for a release |
| Microsoft Store | `microsoft-store-package`, of the workflow Release |
| winget | The release's two MSIs, once it is published |

Most are kept for only a day. The Homebrew tap follows the releases here, so
publishing a release, in step 5, counts for it too, and for
Omarchy once it has prev.

## Pull requests from others

Before merging one, look for the comment that accepts [CLA.md](../CLA.md)
from everyone who wrote a commit in it, those in `Co-authored-by` lines
included. Without it prev can no longer be offered under the commercial
license or in the Mac App Store.

`.github/workflows/cla.yml` helps: when someone comments, and every six
hours, it asks those who have not accepted, sets the check `cla` on the pull
request and records who has on the branch `cla-signatures`. It does not read
`Co-authored-by` lines or stop a merge, and nobody outside Scramble Tools has
signed through it yet, so check by hand as well until someone has.
It stays failed when one of us edits an outsider's pull request on GitHub's
website, as GitHub's signature does not prove the author. Merge anyway once
you know the commit is ours and everyone else has accepted.

## winget and Omarchy

**winget**: the publishing repository has Microsoft's `wingetcreate` write
the manifests of `ScrambleTools.prev` for the release's MSIs, and opens a
pull request with them in `microsoft/winget-pkgs`, where winget's own checks
and reviewers take over. The description, file types and other details are
carried over from the version winget has, so when they change, such as with
a new file type, edit the manifests in that pull request.

**Omarchy**: its package repository, `omacom/omarchy-pkgs`, gets prev as
`prev-bin`, made from the release's x86_64 and aarch64 `-linux.tar.gz`, once
the pull request that adds it is merged. From then on the package's `.omarchy/package.json` watches prev's GitHub releases, so
Omarchy's bot finds a new one within hours, updates the version and
checksums, and merges it once its build passes; nothing is sent from here.
The pull request that adds prev needs the owner's yes. After it, one is
needed only when the packaging changes,
such as a new dependency, a renamed tarball, a moved repository or a new
license, as the bot leaves every other line of the recipe alone.

Once, when 3.0.0 is published: the recipe says `AGPL-3.0-or-later`, which
was right up to 2.6.0. Change its `license` to `GPL-3.0-or-later`, in the pull request
that adds prev if that is still open, moving it to 3.0.0 as well, or else in
a new one, which has to raise `pkgrel` if Omarchy already has 3.0.0. Then
delete this paragraph.

## Microsoft Store

prev costs $4.99 in the Store and stays free as a direct download. The
Store takes payments only for MSIX packages, so prev goes in as one,
beside the installer and winget, which stay as they are.

### The package

`packaging/windows/msix.py` makes the package from the same files as the
installer. Each run of the release workflow builds
`prev-X.Y.Z-x64.msix` and `prev-X.Y.Z-arm64.msix`, installs and starts
them on Windows (`packaging/windows/msix-test.ps1`), and keeps them as the
run's artifacts `msix-x64` and `msix-arm64`. Once they pass, and only if prev
has its name in the Store, the run keeps both for a week as
`microsoft-store-package`, for the publishing repository. They are not among the
release's files: they are unsigned, as the Store signs them, and Windows
installs no unsigned package. The Store checks no signatures inside a
package either, so the DLLs in it stay as their projects ship them.

prev.exe asks Windows whether it runs from a package. If so, the Store
updates it, so Settings has no Updates section, and `prev --version` ends
with "from the Microsoft Store". Two things differ from the installer's
prev:

- Windows keeps the settings, signatures and version history it writes in
  the package's own folder, and removes them with prev. Files an installed
  prev already had there stay in use.
- `prev` works in a terminal, and for agents, without a change to `PATH`.

`packaging/windows/msix/identity.env` alone says who prev is to the
Store. Its values are placeholders until the name is reserved. Copy them
from **Product identity** in Partner Center, and set `PLACEHOLDER=no`:
with placeholders, the run warns and keeps no `microsoft-store-package`.

### Sending it

The publishing repository submits the packages. Microsoft certifies each
update, which can take some days, and then holds it until **Publish now** is
chosen in [Partner Center](https://partner.microsoft.com/dashboard). The
next release cannot be sent before that. The description, screenshots and
everything else stay as they are there, where they are changed by hand.

To set the listing up, once:

1. Register the company that is to own prev in the stores at
   [storedeveloper.microsoft.com](https://storedeveloper.microsoft.com),
   which is free. Microsoft verifies the company, quickest by its D-U-N-S
   number. Being paid also needs a payout account and a tax form in
   Partner Center.
2. In Partner Center, reserve the name prev for a new **MSIX** app, and
   fill in `identity.env` as above.
3. Make the first submission by hand, as the Store's API can only update
   an app that has one: the two packages, the price, a category, the age
   ratings questionnaire, a privacy policy address, a description, a
   screenshot, and the reason for the `runFullTrust` capability, which is
   that prev is a desktop program.
4. Let the publishing repository sign in to the Store, and give it prev's
   Store ID and the price tier for $4.99, as its README says. An update sent
   without a tier would make prev free.

## Mac App Store

The store's prev is built from the release's tag by the workflow App Store
([APP-STORE.md](APP-STORE.md)), which signs it with the certificates the apps
share and keeps `app-store-package` for a day, for the publishing repository.
The release needs its `<release>` in the metainfo, whose summary is the
store's What's New. Once the owner has approved the version it is submitted
for Apple's review, and it goes public when the owner presses **Release This
Version** in App Store Connect after that.

If one of the certificates' secrets is missing, that run fails and names it,
which holds up nothing else.

## Google Play

The store's prev is `run.prev`; the trial to install by hand is
`run.prev.trial`, so a phone can hold both. The workflow Google Play package
is run by hand, for a release on its tag, tries the bundle in an emulator and keeps
`google-play-package`, signed with prev's upload key, for a day, or
30 days from a version's tag. Its number
in Google Play is the run's number. Google Play signs what people install
with a key of its own. Nothing is uploaded from here.

The environment `release` holds the upload key: `ANDROID_KEYSTORE` (the
keystore in base64), `ANDROID_KEYSTORE_PASSWORD` and `ANDROID_KEY_ALIAS`. It
has to be prev's own, as Google Play refuses a key that another app has.

## Windows code signing

Since 2.2.1 the MSI and `prev.exe` are signed with Microsoft's Azure
Artifact Signing (formerly Trusted Signing), under the Scramble Tools
LLC organization, which Windows shows as the publisher. The release
workflow signs while the variables below are set, signing in to Azure
with GitHub's OpenID Connect token, so no secret is stored. To set it
up again, such as in a new account:

1. In the Azure portal, with a subscription, register the resource
   provider `Microsoft.CodeSigning` and create an Artifact Signing
   account (the Basic plan is enough). Note its region's endpoint, such
   as `https://eus.codesigning.azure.net`.
2. In the account, give your own user the role "Artifact Signing
   Identity Verifier", then make an identity validation of type
   Organization for Scramble Tools. Microsoft checks the business's
   registration and may ask for documents; this takes days.
3. Once validated, create a certificate profile of type Public Trust,
   program type None, from that validation; ours is
   `Scramble-Tools-Authority` in the account `Scramble-Tools`.
4. In Microsoft Entra ID, register an app, such as `prev`, and add a
   federated credential for GitHub Actions: organization
   `scrambletools`, repository `prev`, entity type Environment, name
   `release`. GitHub names the run by its ids, so the subject is
   `repo:scrambletools@339924107/prev@1388495165:environment:release`.
   Give the app the role "Artifact Signing Certificate Profile Signer"
   on the account (Access control (IAM), Add role assignment, then
   search for the app by name).
5. Set the repository variables (Settings, Secrets and variables,
   Actions, Variables): `AZURE_CLIENT_ID` (the app's client ID),
   `AZURE_TENANT_ID`, `AZURE_SUBSCRIPTION_ID`, `AZURE_SIGNING_ENDPOINT`,
   `AZURE_SIGNING_ACCOUNT` and `AZURE_CERTIFICATE_PROFILE`. The signing
   steps run once `AZURE_SIGNING_ACCOUNT` is set, and the job fails rather
   than ship an unsigned file as signed.
6. Try it without releasing: run the Release workflow by hand with
   Windows only, and check the signature of `prev.exe` in the artifact.

## macOS signing

As for triib and plaa: releases carry Scramble Tools' Developer ID
signature and are notarized, so Gatekeeper opens a downloaded copy
without asking. `bundle.sh` signs the libraries the app carries, then
the app, with the hardened runtime and a secure timestamp, with the
identity in `PREV_SIGN_IDENTITY` where it is set, else ad hoc, from the
keychain in `PREV_SIGN_KEYCHAIN`, unlocked with
`PREV_SIGN_KEYCHAIN_PASSWORD`. Given `PREV_NOTARY_KEY`,
`PREV_NOTARY_KEY_ID` and `PREV_NOTARY_ISSUER`, it has the app notarized
and staples its ticket, so it opens without asking Apple's servers once
out of the disk image, then signs the disk image, has it notarized and
staples it too.

The release workflow's macOS job runs in the environment `release` and
reads the same variables and secrets as triib's and plaa's: the
repository variables `MACOS_APP_IDENTITY`, `APPLE_API_KEY_ID` and
`APPLE_API_ISSUER`, and the environment's secrets `MACOS_APP_P12`, the
Developer ID Application certificate with its key, `MACOS_P12_PASSWORD`
and `APPLE_API_KEY`, the API key's .p8 file, both base64 encoded. Until
`MACOS_APP_IDENTITY` is set the app is signed ad hoc; once it is, the
job checks that the app, every library and the disk image are signed by
it, that the app and the disk image are notarized with their tickets
stapled, and that Gatekeeper accepts both, and the install test asks
Gatekeeper again. The Homebrew cask in `scrambletools/homebrew-tap` installs
this disk image, and moves to a new release within a day.

## Raspberry Pi

The ordinary ARM64 packages are the Raspberry Pi's too, so it has no
package of its own. The .deb goes on Raspberry Pi OS (64-bit), which is
made from Debian. prev has run on a Raspberry Pi 5, drawing with its GPU.
For each release, the workflow checks that the program, PDFium and the
AppImage load on the Pi 5's kernel, whose pages are 16 KB, and runs prev
and the PDF tests on an emulated Cortex-A53, the Raspberry Pi 3's
processor. A Raspberry Pi 3 or 4 itself has not been tried, and nothing is
built for the 32-bit system.

## The Hyprland rule

Some Hyprland setups make every window slightly see-through. `scripts/install.sh`
adds a rule keeping prev opaque; packages cannot change a user's
configuration, so the package the PKGBUILD builds prints the rule after installing and
the README shows it.
