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
2. **Certificates.** Make a key and a request for a certificate:

   ```sh
   openssl req -new -newkey rsa:2048 -nodes -keyout store.key -out store.csr \
     -subj "/CN=Scramble Tools LLC"
   ```

   In [Certificates](https://developer.apple.com/account/resources/certificates/list)
   upload `store.csr` twice: for an **Apple Distribution** certificate and
   for a **Mac Installer Distribution** one. Download both, then put them
   with the key in one file, choosing a password:

   ```sh
   openssl x509 -inform der -in distribution.cer -out distribution.pem
   openssl x509 -inform der -in mac_installer.cer -out installer.pem
   openssl pkcs12 -export -legacy -inkey store.key -in distribution.pem -out app.p12
   openssl pkcs12 -export -legacy -inkey store.key -in installer.pem -out installer.p12
   ```

3. **Provisioning profile.** In [Profiles](https://developer.apple.com/account/resources/profiles/list)
   make a **Mac App Store Connect** profile for `run.prev` with the Apple
   Distribution certificate, and download it.
4. **The app.** In [App Store Connect](https://appstoreconnect.apple.com/apps)
   add a new app: macOS, English (U.S.), bundle ID `run.prev`, SKU `prev`.
5. **GitHub.** In the repository's environment `release` add the secrets
   `APP_STORE_APP_P12`, `APP_STORE_INSTALLER_P12` and `APP_STORE_PROFILE`,
   each file base64 encoded (`base64 -w0 app.p12`), and
   `APP_STORE_P12_PASSWORD`. The App Store Connect API key is the one
   notarization uses (`docs/RELEASING.md`); its role must be App Manager
   or Developer.

The workflow App Store, run by hand with "check the setup", tells what of
this is right and what is missing, without changing anything.

Keep `store.key` safe or delete it: the .p12 files hold the same key.

## Releasing

Apple's terms and the AGPL do not go together, so the store can have only
versions after 2.6.0, which are under the MIT License.

1. Run the workflow App Store by hand with "check with Apple": it builds
   prev for both kinds of Mac in one app, signs it, and has Apple check
   the package. "upload" sends it to App Store Connect as well, where it
   can be tried with TestFlight. Neither submits it.
2. In App Store Connect choose the build for the version, answer what is
   asked, and submit it for review.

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
