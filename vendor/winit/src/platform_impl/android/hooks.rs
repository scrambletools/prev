//! What an app under a toolkit such as iced cannot reach through winit: the `AndroidApp` it starts
//! with, a keyboard of the app's own, the text it types and a new layout when the insets change.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use android_activity::{AndroidApp, AndroidAppWaker};

use crate::window::Theme;

static APP: OnceLock<(AndroidApp, AndroidAppWaker)> = OnceLock::new();
static KEYBOARD: OnceLock<fn(bool)> = OnceLock::new();
static RETURNED: OnceLock<fn()> = OnceLock::new();
static TEXT: Mutex<Vec<String>> = Mutex::new(Vec::new());
static SIZE: Mutex<Option<(u32, u32)>> = Mutex::new(None);
static THEME: Mutex<Option<Theme>> = Mutex::new(None);
static RELAYOUT: AtomicBool = AtomicBool::new(false);

fn text() -> MutexGuard<'static, Vec<String>> {
    TEXT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn wake() {
    if let Some((_, waker)) = APP.get() {
        waker.wake();
    }
}

/// The app of event loops built without [`with_android_app`].
///
/// [`with_android_app`]: crate::platform::android::EventLoopBuilderExtAndroid::with_android_app
pub fn set_android_app(app: AndroidApp) {
    let waker = app.create_waker();
    let _ = APP.set((app, waker));
}

/// Shows or hides the keyboard in place of the activity's own call.
pub fn set_keyboard_handler(handler: fn(bool)) {
    let _ = KEYBOARD.set(handler);
}

/// Called when Android gives the app a new window to draw in, as on the way back from another app.
/// The surfaces of the one before are dead, so the app has to make its window again; until it does,
/// it is asked to draw nothing.
pub fn set_return_handler(handler: fn()) {
    let _ = RETURNED.set(handler);
}

/// Reports `text` as an input method's.
pub fn commit_text(typed: String) {
    text().push(typed);
    wake();
}

/// The size of the window's surface, as Android's `surfaceChanged` has it. The native window's own
/// is of no use after the first frame: it stays at what the swapchain asked for.
pub fn set_size(width: u32, height: u32) {
    *SIZE.lock().unwrap_or_else(PoisonError::into_inner) = Some((width, height));
    relayout();
}

/// The system's theme, once it has changed: the native configuration can keep the one before.
pub fn set_theme(theme: Theme) {
    *THEME.lock().unwrap_or_else(PoisonError::into_inner) = Some(theme);
}

/// Reports the window's size again, such as when its insets changed.
pub fn relayout() {
    RELAYOUT.store(true, Ordering::Release);
    wake();
}

pub(super) fn size() -> Option<(u32, u32)> {
    *SIZE.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn theme() -> Option<Theme> {
    *THEME.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn android_app() -> Option<AndroidApp> {
    APP.get().map(|(app, _)| app.clone())
}

pub(super) fn window_returned() {
    if let Some(handler) = RETURNED.get() {
        handler();
    }
}

pub(super) fn show_keyboard(show: bool) -> bool {
    KEYBOARD.get().map(|handler| handler(show)).is_some()
}

pub(super) fn take_text() -> Vec<String> {
    std::mem::take(&mut *text())
}

pub(super) fn take_relayout() -> bool {
    RELAYOUT.swap(false, Ordering::AcqRel)
}

pub(super) fn has_incoming() -> bool {
    RELAYOUT.load(Ordering::Acquire) || !text().is_empty()
}
