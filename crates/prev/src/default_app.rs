//! Makes prev the system's default app for the file types it opens. This changes only the system's setting, never
//! prev's own.

use prev_store::APP;
use scramble_system::default_app::Opener;
pub use scramble_system::default_app::{Done, Failure, Share};

use crate::filetype;

const OLD_ID: &str = "io.github.scrambletools.prev";

fn opener() -> Opener {
    Opener {
        entry: "run.prev",
        registered: "prev",
        mime_types: filetype::supported_mime_types().collect(),
        // The rarer types are left to Finder's Get Info, as macOS asks the user to confirm each one.
        content_types: vec![
            "com.adobe.pdf",
            "public.png",
            "public.jpeg",
            "public.heic",
            "com.compuserve.gif",
            "public.tiff",
            "org.webmproject.webp",
            "public.avif",
        ],
        extensions: filetype::EXTENSIONS.to_vec(),
    }
}

pub async fn make_default() -> Result<Done, Failure> {
    opener().ask().await
}

/// How many of the file types prev opens now; `None` when that cannot be told.
pub async fn status() -> Option<Share> {
    opener().share()
}

/// Hands this prev the defaults given to prev under its old app ID. macOS asks the user, so only once there.
pub async fn move_old_defaults() {
    if cfg!(target_os = "linux") {
        opener().take_over(OLD_ID);
    } else if cfg!(target_os = "macos") && APP.is_production() {
        let Some(marker) = APP.state_dir().map(|dir| dir.join("default-app-moved")) else {
            return;
        };
        if !marker.exists() && opener().take_over(OLD_ID) {
            let _ = prev_store::atomic::write_in_folder(&marker, b"");
        }
    }
}
