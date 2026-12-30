# The Mac App Store version

The Mac App Store's prev is built from the same source as the download,
with the cargo feature `app-store`. Both have the app id `run.prev`, so a
Mac has one or the other in Applications.

## What sets it apart

- **The App Sandbox.** macOS shows prev only the files the user opens or
  saves in it, from Finder, by a drop or in a dialog. Settings, recent
  files, versions and signatures are in
  `~/Library/Containers/run.prev/Data`. Whether prev is sandboxed is asked
  as it runs (`prev_store::sandbox::active`), so a development build signed
  with the sandbox behaves the same:
  - Recent files, and folders chosen in Settings, keep a security-scoped
    bookmark, which gives access again after a restart.
  - A file is saved through the replacement folder macOS gives for it, as
    prev may write nothing else beside it.
  - Pictures of a Markdown file show once the user picks their folder.
  - Pages exported as several images ask for a folder.
  - Agents open only files the user has opened before, and export only to
    Downloads.
  - Settings does not offer to make prev the default app, which macOS
    lets no sandboxed app do. Finder's Get Info does it.
- **No updater**, as the store updates its apps.
- **The languages of text recognition come with the app**, those of
  prev's interface, instead of being downloaded: an app in the store may
  add nothing to itself.
- **No private API.** winit blurs windows through the window server's
  private library and takes some cursors by undocumented names; its
  feature `app-store` leaves these out (`vendor/PATCHES.md`).
- **Privacy Policy** in the app's menu opens `https://prev.run/privacy`.

`packaging/macos/app-store.entitlements` lists what the sandbox allows and
why.

## Building and trying it

On a Mac:

```sh
packaging/macos/bundle.sh --app-store --arch arm64 --out target/store
packaging/macos/sandbox-test.py target/store/prev-dev.app
```

The first makes a development build signed ad hoc, which runs in the
sandbox as the store's does. The second opens files as Finder does and
edits them as an agent does, and checks what prev may and may not do. The
workflow App Store runs both when the parts above change.

## Setting up

Once, in Scramble Tools' Apple Developer account:

1. **App ID.** In [Identifiers](https://developer.apple.com/account/resources/identifiers/list)
   register the explicit App ID `run.prev`, for macOS, with no extra
   capabilities.
2. **The app.** In [App Store Connect](https://appstoreconnect.apple.com/apps)
   add a new app: macOS, English (U.S.), bundle ID `run.prev`, SKU `prev`.
3. **Signing.** On a Mac with Xcode, sign in to Scramble Tools' Apple
   account in Xcode's settings.

There are no certificates or profiles to make for this:
`packaging/app-store/export.sh` has Xcode sign with those Apple keeps for
the team, which it makes and renews itself.

**No App Store key goes in this repository**, neither in its files nor in
its GitHub settings. The key in the environment `release` only notarizes
the direct download (`docs/RELEASING.md`), and may not sign for the store.

The workflow App Store, run by hand with "check the setup", tells with that
key what of this is right, uploading nothing. Its last step, signing an
empty app, fails, as the key may not do that.

## The first version

Apple's terms and the GPL do not go together, but Scramble Tools owns prev's
code and can put it in the store under Apple's terms. It cannot do so with
other people's GPL or LGPL code, so none may be in this build, which
`scripts/check-store-licenses.sh` checks. Versions up to 2.6.0 contain MuPDF,
under the AGPL, and stay out of the store.

1. Run the workflow App Store by hand. With "build" it builds prev for
   both kinds of Mac in one app, the artifact `app-store-app`, to be signed
   on the Mac:

   ```sh
   ditto -x -k prev.app.zip dist
   packaging/app-store/export.sh --upload dist/prev.app packaging/macos/app-store.entitlements dist
   ```

   This needs the Mac's unlocked desktop, in Terminal rather than over ssh.
   It signs the app, checks the package and sends it to App Store Connect;
   without `--upload` nothing is sent. After an upload the build can be tried
   with TestFlight. This does not submit it.
2. In App Store Connect choose the build for the version, answer what is
   asked, choose **Manually release this version**, and submit it for
   review.

## Updates

Updates are to go through Scramble Tools' publishing repository, which is
not ready yet, as are the shared certificates (Apple Distribution and Mac
Installer Distribution). The plan: the run on the version's tag signs with
the shared certificates and keeps `app-store-package`; the publishing
repository uploads it, and no App Store key is stored here.

Until then, send an update as the first version, from the Mac, and leave
the repository variable `APP_STORE_UPDATES` unset. The workflow can already
upload a release, prepare its version in App Store Connect and, once
approved, submit it, but only with an App Store key, so with the variable
set it would stop at signing.

Two things are left to prev's owner, for every version:

1. **Approve it for Apple's review.** The workflow waits for a review of
   the environment `store-approval` on GitHub
   ([Approving a store release](RELEASING.md#approving-a-store-release)).
   The prepared version can be looked at in App Store Connect first. Once
   approved, that very build is submitted; if the version has another build
   by then, or the environment has no reviewer, nothing is.
2. **Release it.** Apple holds a version that passed as "Pending Developer
   Release", and says so by mail, until the owner presses **Release This
   Version** on its page in App Store Connect. Nothing here presses it, and
   `submit.py` refuses to submit a version that Apple would release by
   itself.

- What's New is the release's summary in `data/run.prev.metainfo.xml`,
  without the sentences that name other systems. See it with
  `packaging/app-store/submit.py --notes X.Y.Z`.
- The encryption answer is the one the released version has. The rest of
  the listing stays as it is, and is changed in App Store Connect.
- When Apple rejects a version, or a job fails, the direct download is not
  touched. Send the version again as a new build, with a higher number.

Each upload has a higher build number, the workflow's run number, so a
version can be uploaded again.

App Store Connect asks about encryption. prev has its own standard
encryption, besides macOS's: TLS for the assistant's providers, and AES
and RSA in protected and signed PDFs.

## Screenshots

`packaging/app-store/screenshots.py` opens the documents beside it in prev
and takes the store's screenshots, 2880x1800. The workflow App Store,
run by hand with "Take the store's screenshots", takes them on a Mac and
keeps them as an artifact.
