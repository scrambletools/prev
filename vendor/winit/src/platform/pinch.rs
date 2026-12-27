//! prev: whether a trackpad pinch zooms what is under the pointer.

use std::sync::atomic::{AtomicBool, Ordering};

static ZOOMS: AtomicBool = AtomicBool::new(false);

/// Sets whether the pointer is over something a pinch zooms.
pub fn set_zooms(zooms: bool) {
    ZOOMS.store(zooms, Ordering::Relaxed);
}

pub(crate) fn zooms() -> bool {
    ZOOMS.load(Ordering::Relaxed)
}
