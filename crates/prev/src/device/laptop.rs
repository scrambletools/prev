//! Android gives a process one window here, so each window more is an activity with a process of its own: `Window.java` and the manifest have them.

use std::fs::File as Lock;
use std::sync::OnceLock;

use scramble_system::android as java;
use scramble_system::android::jni::JNIEnv;
use scramble_system::android::jni::errors::Result as Java;
use scramble_system::android::jni::objects::{JClass, JObject, JValue};
use scramble_system::files::File;

use crate::dialog::phone;

/// The windows `Window.java` has beyond the first.
const MORE: u32 = 7;

static CLOSED: OnceLock<fn() -> bool> = OnceLock::new();

pub(crate) fn class<'a>(env: &mut JNIEnv<'a>, context: &JObject) -> Java<JClass<'a>> {
    java::class(env, context, "run.prev.Window")
}

/// Whether this is a computer, by what its maker says of it, and not a phone or tablet.
pub fn is_one() -> bool {
    static IS: OnceLock<bool> = OnceLock::new();
    *IS.get_or_init(|| {
        let said = java::with_context(|env, context| {
            let class = class(env, context)?;
            let context = [JValue::Object(context)];
            let to_answer = "(Landroid/content/Context;)Z";
            env.call_static_method(class, "isComputer", to_answer, &context)?
                .z()
        });
        said == Some(true)
    })
}

/// The window this process has: none, or the number its name in the manifest ends with.
pub fn number() -> u32 {
    static NUMBER: OnceLock<u32> = OnceLock::new();
    *NUMBER.get_or_init(|| {
        let name = std::fs::read("/proc/self/cmdline").unwrap_or_default();
        let name = name.split(|byte| *byte == 0).next().unwrap_or_default();
        let name = String::from_utf8_lossy(name);
        let number = name
            .rsplit_once(":window")
            .map(|(_, number)| number.parse());
        number.and_then(Result::ok).unwrap_or(0)
    })
}

fn lock_of(number: u32) -> Option<Lock> {
    Lock::create(phone::kept().join(format!("window-{number}"))).ok()
}

/// None while a window has the number.
fn free(number: u32) -> Option<Lock> {
    lock_of(number).filter(|lock| lock.try_lock().is_ok())
}

/// Keeps this window's number from being given to another, as long as the process runs.
pub fn claim() {
    static LOCK: OnceLock<Option<Lock>> = OnceLock::new();
    LOCK.get_or_init(|| {
        let own = lock_of(number()).filter(|lock| lock.lock().is_ok());
        for other in (1..=MORE).filter(|other| *other != number()) {
            if let Some(_free) = free(other) {
                let _ = std::fs::remove_dir_all(phone::copies_of(other));
            }
        }
        own
    });
}

/// Opens another window with `files`, or an empty one. False if there are as many as can be.
pub fn open_window(files: &[File]) -> bool {
    let Some(number) =
        (1..=MORE).find(|number| *number != self::number() && free(*number).is_some())
    else {
        return false;
    };
    let files: Vec<String> = files
        .iter()
        .map(|file| file.address().into_owned())
        .collect();
    java::on_main(move |env, activity| {
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let class = class(env, activity)?;
        let files = java::strings(env, &files)?;
        let what = [
            JValue::Object(activity),
            JValue::Int(number as i32),
            JValue::Object(&files),
        ];
        let to_nothing = "(Landroid/app/Activity;I[Ljava/lang/String;)V";
        env.call_static_method(class, "open", to_nothing, &what)?;
        Ok(())
    })
}

/// Shows this window again after the person closed it, as something in it has to be answered first.
pub fn open_again() {
    java::with_context(|env, context| {
        let class = class(env, context)?;
        let what = [JValue::Object(context), JValue::Int(number() as i32)];
        let to_nothing = "(Landroid/content/Context;I)V";
        env.call_static_method(class, "again", to_nothing, &what)?;
        Ok(())
    });
}

/// What the title bar, the taskbar and the overview call the window.
pub fn name(name: &str) {
    let name = name.to_owned();
    java::on_main(move |env, activity| {
        let class = class(env, activity)?;
        let name = env.new_string(name)?;
        let what = [JValue::Object(activity), JValue::Object(&name)];
        let to_nothing = "(Landroid/app/Activity;Ljava/lang/String;)V";
        env.call_static_method(class, "name", to_nothing, &what)?;
        Ok(())
    });
}

pub fn fill_screen(fills: bool) {
    java::on_main(move |env, activity| {
        let class = class(env, activity)?;
        let what = [JValue::Object(activity), JValue::Bool(fills.into())];
        let to_nothing = "(Landroid/app/Activity;Z)V";
        env.call_static_method(class, "fillScreen", to_nothing, &what)?;
        Ok(())
    });
}

/// Closes the window and ends its process, as winit can't start twice in one.
pub fn end() {
    if !java::on_main(ended) {
        java::with_context(ended);
    }
}

fn ended(env: &mut JNIEnv, context: &JObject) -> Java<()> {
    let class = class(env, context)?;
    let what = [JValue::Object(context)];
    env.call_static_method(class, "end", "(Landroid/content/Context;)V", &what)?;
    Ok(())
}

/// Calls `handler` when the person closes the window, unless it returns false as nothing runs in it yet.
pub fn on_closed(handler: fn() -> bool) {
    let _ = CLOSED.set(handler);
}

#[unsafe(no_mangle)]
extern "system" fn Java_run_prev_Window_closed(_: JNIEnv, _: JObject) {
    if is_one() && !CLOSED.get().is_some_and(|handler| handler()) {
        java::with_context(ended);
    }
}
