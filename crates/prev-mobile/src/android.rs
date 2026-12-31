//! Files, links, the keyboard and the safe area, from `packaging/android/MainActivity.java`.

#![allow(unsafe_code)]

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};

use iced::Padding;
use jni::objects::{JObject, JString, JValue};
use jni::sys::{jboolean, jint};
use jni::{EnvUnowned, JavaVM, jni_sig, jni_str};
use winit::platform::android::activity::AndroidApp;
use winit::platform::android::{
    commit_text, relayout, set_android_app, set_keyboard_handler, set_return_handler, set_size,
    set_theme,
};
use winit::window::Theme;

type Open = Box<dyn Fn(PathBuf) + Send + Sync>;

/// Markdown often comes as `application/octet-stream`.
const OPENS: &str = "application/pdf image/* text/* application/json application/xml \
    application/yaml application/x-yaml application/toml application/octet-stream";

static APP: OnceLock<AndroidApp> = OnceLock::new();
static OPEN: OnceLock<Open> = OnceLock::new();
/// Files that came before the app could open them.
static EARLY: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static RETURNED: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static INSETS: Mutex<Padding> = Mutex::new(Padding::ZERO);

/// Android's log gets what a program prints.
struct Printed;

impl log::Log for Printed {
    fn enabled(&self, about: &log::Metadata<'_>) -> bool {
        about.level() <= log::Level::Warn || about.target().starts_with("iced_wgpu")
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            println!("{}: {}", record.target(), record.args());
        }
    }

    fn flush(&self) {}
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    if log::set_logger(&Printed).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    let _ = APP.set(app.clone());
    set_android_app(app);
    set_keyboard_handler(|show| {
        call(|env, activity| {
            env.call_method(
                activity,
                jni_str!("keyboard"),
                jni_sig!("(Z)V"),
                &[JValue::from(show)],
            )
            .map(drop)
        });
    });
    if let Err(error) = crate::run() {
        eprintln!("prev: {error}");
    }
}

fn call(method: impl FnOnce(&mut jni::Env<'_>, &JObject<'_>) -> jni::errors::Result<()>) {
    let Some(app) = APP.get() else {
        return;
    };
    // SAFETY: the VM outlives the app, and the activity is a global reference that is never freed
    // here; the process ends with the activity.
    let called = unsafe {
        let vm = JavaVM::from_raw(app.vm_as_ptr().cast());
        vm.attach_current_thread(|env| {
            let activity = JObject::from_raw(env, app.activity_as_ptr().cast());
            let called = method(env, &activity);
            if called.is_err() {
                env.exception_clear();
            }
            called
        })
    };
    if let Err(error) = called {
        eprintln!("prev: {error}");
    }
}

fn call_plain(name: &'static jni::strings::JNIStr) {
    call(|env, activity| {
        env.call_method(activity, name, jni_sig!("()V"), &[])
            .map(drop)
    });
}

fn call_with(name: &'static jni::strings::JNIStr, text: &str) {
    call(|env, activity| {
        let text = env.new_string(text)?;
        env.call_method(
            activity,
            name,
            jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::from(&text)],
        )
        .map(drop)
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_run_prev_MainActivity_opened<'a>(
    mut env: EnvUnowned<'a>,
    _activity: JObject<'a>,
    path: JString<'a>,
) {
    let path = env
        .with_env(|env| path.try_to_string(env))
        .resolve::<jni::errors::LogErrorAndDefault>();
    if path.is_empty() {
        return;
    }
    let mut early = EARLY.lock().unwrap_or_else(PoisonError::into_inner);
    match OPEN.get() {
        Some(open) => open(path.into()),
        None => early.push(path.into()),
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_run_prev_MainActivity_typed<'a>(
    mut env: EnvUnowned<'a>,
    _activity: JObject<'a>,
    text: JString<'a>,
) {
    let text = env
        .with_env(|env| text.try_to_string(env))
        .resolve::<jni::errors::LogErrorAndDefault>();
    if !text.is_empty() {
        commit_text(text);
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_run_prev_MainActivity_inset(
    _env: EnvUnowned<'_>,
    _activity: JObject<'_>,
    top: jint,
    right: jint,
    bottom: jint,
    left: jint,
) {
    let new = Padding {
        top: top as f32,
        right: right as f32,
        bottom: bottom as f32,
        left: left as f32,
    };
    let mut insets = INSETS.lock().unwrap_or_else(PoisonError::into_inner);
    if *insets != new {
        *insets = new;
        relayout();
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_run_prev_MainActivity_sized(
    _env: EnvUnowned<'_>,
    _activity: JObject<'_>,
    width: jint,
    height: jint,
) {
    set_size(width.unsigned_abs(), height.unsigned_abs());
}

#[unsafe(no_mangle)]
extern "system" fn Java_run_prev_MainActivity_themed(
    _env: EnvUnowned<'_>,
    _activity: JObject<'_>,
    dark: jboolean,
) {
    set_theme(if dark { Theme::Dark } else { Theme::Light });
}

/// Has files that other apps hand to prev go to `open`.
pub fn start(open: impl Fn(PathBuf) + Send + Sync + 'static) {
    let mut early = EARLY.lock().unwrap_or_else(PoisonError::into_inner);
    early.drain(..).for_each(&open);
    let _ = OPEN.set(Box::new(open));
}

/// Has `returned` called when the app needs to open its window again.
pub fn on_return(returned: impl Fn() + Send + Sync + 'static) {
    let _ = RETURNED.set(Box::new(returned));
    set_return_handler(|| {
        if let Some(returned) = RETURNED.get() {
            returned();
        }
    });
}

/// Shows the system's file picker, of whose file prev gets a copy.
pub fn pick() {
    call_with(jni_str!("pick"), OPENS);
}

/// Shows the system's photo picker, which gives prev only the photo picked.
pub fn pick_photo() {
    call_plain(jni_str!("pickPhoto"));
}

pub fn open_url(url: &str) {
    call_with(jni_str!("openUrl"), url);
}

pub fn copy(text: &str) {
    call_with(jni_str!("copyText"), text);
}

/// What Android's Back button does where there is nothing to go back to.
pub fn leave() {
    call_plain(jni_str!("leave"));
}

pub fn font_folders() -> Vec<PathBuf> {
    vec!["/system/fonts".into()]
}

/// The room the system's bars, the camera and rounded corners take.
pub fn insets() -> Padding {
    let insets = *INSETS.lock().unwrap_or_else(PoisonError::into_inner);
    let density = APP.get().and_then(|app| app.config().density());
    let scale = density.map_or(1.0, |dpi| dpi as f32 / 160.0);
    Padding {
        top: insets.top / scale,
        right: insets.right / scale,
        bottom: insets.bottom / scale,
        left: insets.left / scale,
    }
}
