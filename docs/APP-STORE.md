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
3. **Signing**, in one of two ways:
   - On a Mac with Xcode, signed in to Scramble Tools' Apple account in
     Xcode's settings.
   - On GitHub, with a key, which updates need. In [Users and Access, Integrations](https://appstoreconnect.apple.com/access/integrations/api)
     generate a team key with the access **Admin**, which signing with
     certificates that Apple keeps asks for. In the repository's
     environment `release` add the secret `APP_STORE_API_KEY`, the text of
     the key's .p8 file, and the variable `APP_STORE_API_KEY_ID`, its ID.
     The issuer is the one notarization uses (`docs/RELEASING.md`). An
     Admin key can manage the whole account, so it belongs nowhere else.

There are no certificates or profiles to make: `packaging/app-store/export.sh`
has Xcode sign with those Apple keeps for the team, which it makes and
renews itself.

The workflow App Store, run by hand with "check the setup", tells what of
this is right and tries the key by signing an empty app, uploading nothing.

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
   without `--upload` nothing is sent. With the key on GitHub, the
   workflow's "sign" and "upload" do the same there. After an upload the
   build can be tried with TestFlight. Neither way submits it.
2. In App Store Connect choose the build for the version, answer what is
   asked, choose **Manually release this version**, and submit it for
   review.

## Updates

Once the first version is in the store, set the repository variable
`APP_STORE_UPDATES` to `true`. From then on publishing a release also
builds that version for the store, uploads it and prepares it in App Store
Connect: the version, its What's New and its build. Until then a release
sends nothing to Apple.

Two things are left to prev's owner, for every version:

1. **Approve it for Apple's review.** The run then waits for a review of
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
  touched. Run the failed job again when only `prepare` or `submit`
  failed. Otherwise send the release again with a new build number:
  `gh workflow run app-store.yml --ref vX.Y.Z -f package=submit`, which
  waits for approval too; `package=prepare` stops before that.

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
