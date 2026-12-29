//! prev's updates from its GitHub releases, through scramble-ui's updater.

use scramble_ui::update::{App, Install, Kind, MacFormat, Updater};

/// The public half of prev's update key, which signs each release's manifest.
const KEY: &str = "b3efea1158133cc97059fd4539f1e2acc9d53114419d1b2113392ea59e4d7923";

/// The installs prev updates itself; Homebrew, Arch and Flatpak installs get a notice.
/// So does a program on its own outside a `bin` folder, as an update of it
/// would leave out PDFium.
const INSTALLS: &[Kind] = &[
    Kind::WindowsMsi,
    Kind::WindowsZip,
    Kind::MacDiskImage,
    Kind::AppImage,
    Kind::Tarball,
    Kind::Deb,
    Kind::Rpm,
];

/// prev's Arch package builds from its release's PKGBUILD, as the AUR has none.
const ARCH: &str = "mkdir -p prev-update && cd prev-update && curl -fLO 'https://github.com/scrambletools/prev/releases/latest/download/{PKGBUILD,prev.install}' && makepkg -si";

pub const APP: App = App {
    name: "prev",
    repo: "scrambletools/prev",
    version: env!("CARGO_PKG_VERSION"),
    // The App Store updates what it installs, and lets no app update itself.
    production: prev_store::paths::PRODUCTION && !cfg!(feature = "app-store"),
    key: KEY,
    mac: MacFormat::DiskImage,
    installs: INSTALLS,
    arch: Some(ARCH),
};

/// The Updates row; the `example-update` feature shows the next release in it, for the website's pictures.
pub fn updater() -> Updater {
    if cfg!(feature = "example-update") {
        let (release, patch) = APP.version.rsplit_once('.').expect("a version");
        let patch: u32 = patch.parse().expect("a patch number");
        let appimage = Install::AppImage {
            file: "prev.AppImage".into(),
        };
        return Updater::example(APP, &format!("{release}.{}", patch + 1), appimage);
    }
    // The Microsoft Store updates what it installs, too; its package holds
    // the same prev.exe as the installer.
    Updater::new(App {
        production: APP.production && !prev_store::package::active(),
        ..APP
    })
}
