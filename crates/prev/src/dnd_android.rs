//! Android's drag and drop, which `Window.java` passes on: a drag has one file or text, and those of prev's own windows also say that it is pages.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use scramble_system::android as java;
use scramble_system::android::jni::JNIEnv;
use scramble_system::android::jni::errors::Result as Java;
use scramble_system::android::jni::objects::{JClass, JObject, JObjectArray, JValue};
use scramble_system::android::jni::sys::{jboolean, jfloat};
use scramble_system::files::File;

use crate::device::laptop;
use crate::dialog::phone;
use crate::dnd::{Action, Drag, DragEvent, URI_LIST_MIME};
use crate::paste::PAGES_TYPE;

/// prev has one window in a process.
pub const WINDOW: usize = 1;
const TEXT: &str = "text/plain";

type Handler = Box<dyn Fn(DragEvent) + Send + Sync>;

static HANDLER: OnceLock<Handler> = OnceLock::new();
static ACCEPTED: OnceLock<Vec<String>> = OnceLock::new();
static PREFER_MOVE: AtomicBool = AtomicBool::new(false);
static INSIDE: AtomicBool = AtomicBool::new(false);
static MOVED: AtomicBool = AtomicBool::new(false);
/// What a drag from this window carries.
static OWN: Mutex<Vec<(String, Vec<u8>)>> = Mutex::new(Vec::new());

fn own() -> MutexGuard<'static, Vec<(String, Vec<u8>)>> {
    OWN.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn set_drag_handler(handler: impl Fn(DragEvent) + Send + Sync + 'static) {
    let _ = HANDLER.set(Box::new(handler));
}

pub fn set_accepted_mimes(mimes: Vec<String>) {
    let _ = ACCEPTED.set(mimes);
}

pub fn set_prefer_move(prefer: bool) {
    PREFER_MOVE.store(prefer, Ordering::Relaxed);
}

pub fn control_held() -> bool {
    false
}

fn emit(event: DragEvent) {
    if let Some(handler) = HANDLER.get() {
        handler(event);
    }
}

fn of<'a>(data: &'a [(String, Vec<u8>)], wanted: &str) -> Option<&'a [u8]> {
    let (_, bytes) = data.iter().find(|(kind, _)| kind == wanted)?;
    Some(bytes)
}

/// Another app reads a file only where `SharedFile` gives it.
fn shared(data: &[(String, Vec<u8>)]) -> Option<PathBuf> {
    let folder = phone::fresh("shared").ok()?;
    if let Some(list) = of(data, URI_LIST_MIME) {
        let list = crate::dnd::parse_uri_list(&String::from_utf8_lossy(list));
        let from = scramble_system::files::path_of(list.first()?)?;
        let to = folder.join(from.file_name()?);
        std::fs::copy(&from, &to).ok()?;
        return Some(to);
    }
    let (_, bytes) = data.iter().find(|(kind, _)| kind == "image/png")?;
    let to = folder.join("image.png");
    std::fs::write(&to, bytes).ok()?;
    Some(to)
}

pub fn start_drag(drag: Drag) -> bool {
    if !laptop::is_one() {
        return false;
    }
    let Drag { data, icon, .. } = drag;
    let text = of(&data, TEXT).map(|text| String::from_utf8_lossy(text).into_owned());
    let file = shared(&data);
    if file.is_none() && text.is_none() {
        return false;
    }
    let media_type = file.as_deref().map(phone::media_type);
    let mut types: Vec<String> = data.iter().map(|(kind, _)| kind.clone()).collect();
    types.extend(media_type.map(str::to_owned));
    *own() = data;
    MOVED.store(false, Ordering::Relaxed);
    java::on_main(move |env, activity| {
        let started = started(env, activity, &types, file.as_deref(), text, icon);
        if started.is_err() {
            emit(DragEvent::SourceEnded { action: None });
        }
        started
    })
}

fn started(
    env: &mut JNIEnv,
    activity: &JObject,
    types: &[String],
    file: Option<&Path>,
    text: Option<String>,
    icon: Option<crate::dnd::Icon>,
) -> Java<()> {
    let class = laptop::class(env, activity)?;
    let types: Vec<&str> = types.iter().map(String::as_str).collect();
    let types = java::strings(env, &types)?;
    let string = |text: Option<&str>| match text {
        Some(text) => env.new_string(text).map(JObject::from),
        None => Ok(JObject::null()),
    };
    let path = string(file.map(Path::to_string_lossy).as_deref())?;
    let media_type = string(file.map(phone::media_type))?;
    let text = string(text.as_deref())?;
    let (width, height, colors) = icon.map_or((0, 0, Vec::new()), |icon| {
        let pixels = icon.rgba.as_chunks::<4>().0.iter();
        let colors = pixels
            .map(|[red, green, blue, alpha]| i32::from_be_bytes([*alpha, *red, *green, *blue]));
        (icon.width as i32, icon.height as i32, colors.collect())
    });
    let picture = env.new_int_array(colors.len() as i32)?;
    env.set_int_array_region(&picture, 0, &colors)?;
    let what = [
        JValue::Object(activity),
        JValue::Object(&types),
        JValue::Object(&path),
        JValue::Object(&media_type),
        JValue::Object(&text),
        JValue::Object(&picture),
        JValue::Int(width),
        JValue::Int(height),
    ];
    let to_nothing = "(Landroid/app/Activity;[Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;[III)V";
    env.call_static_method(class, "drag", to_nothing, &what)?;
    Ok(())
}

/// A file another app let go here. That app may take long to name it.
pub fn file(address: &str) -> File {
    let said = java::with_context(|env, context| {
        let class = laptop::class(env, context)?;
        let address = env.new_string(address)?;
        let what = [JValue::Object(context), JValue::Object(&address)];
        let to_both = "(Landroid/content/Context;Ljava/lang/String;)[Ljava/lang/String;";
        let both = env.call_static_method(class, "about", to_both, &what)?;
        strings(env, &both.l()?.into())
    });
    let mut said = said.unwrap_or_default().into_iter();
    File {
        path: address.into(),
        name: said.next().flatten(),
        size: None,
        media_type: said.next().flatten(),
    }
}

fn strings(env: &mut JNIEnv, array: &JObjectArray) -> Java<Vec<Option<String>>> {
    (0..env.get_array_length(array)?)
        .map(|index| {
            let text = env.get_object_array_element(array, index)?;
            java::text(env, text)
        })
        .collect()
}

#[unsafe(no_mangle)]
extern "system" fn Java_run_prev_Window_offered(_: JNIEnv, _: JClass, _: JObjectArray) -> jboolean {
    INSIDE.store(false, Ordering::Relaxed);
    (HANDLER.get().is_some()).into()
}

#[unsafe(no_mangle)]
extern "system" fn Java_run_prev_Window_over(_: JNIEnv, _: JClass, x: jfloat, y: jfloat) {
    let (surface, x, y) = (WINDOW, f64::from(x), f64::from(y));
    emit(if INSIDE.swap(true, Ordering::Relaxed) {
        DragEvent::Moved { surface, x, y }
    } else {
        let accepted = true;
        DragEvent::Entered {
            surface,
            x,
            y,
            accepted,
        }
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_run_prev_Window_left(_: JNIEnv, _: JClass) {
    INSIDE.store(false, Ordering::Relaxed);
    emit(DragEvent::Left { surface: WINDOW });
}

/// The type to take from a drag of this window's own, as the other systems choose it.
fn chosen() -> Option<(String, Vec<u8>)> {
    let own = own();
    let accepted = ACCEPTED.get()?;
    let chosen = accepted
        .iter()
        .find_map(|wanted| own.iter().find(|(kind, _)| kind == wanted));
    chosen.cloned()
}

#[unsafe(no_mangle)]
extern "system" fn Java_run_prev_Window_dropped(
    mut env: JNIEnv,
    _: JClass,
    x: jfloat,
    y: jfloat,
    from_here: jboolean,
    types: JObjectArray,
    files: JObjectArray,
    text: JObject,
) -> jboolean {
    let read = (|| -> Java<_> {
        let types = strings(&mut env, &types)?;
        let files = strings(&mut env, &files)?;
        Ok((types, files, java::text(&mut env, text)?))
    })();
    let Some((types, files, text)) = java::told(&mut env, read) else {
        return 0;
    };
    let files: Vec<String> = files.into_iter().flatten().collect();
    let pages = types.iter().flatten().any(|kind| kind == PAGES_TYPE);
    let action = if from_here != 0 && PREFER_MOVE.load(Ordering::Relaxed) {
        Action::Move
    } else {
        Action::Copy
    };
    MOVED.store(action == Action::Move, Ordering::Relaxed);
    let drop = move |(mime, data)| {
        emit(DragEvent::Dropped {
            surface: WINDOW,
            x: f64::from(x),
            y: f64::from(y),
            mime,
            data,
            action,
        });
    };
    if from_here != 0 {
        return chosen().map(drop).is_some().into();
    }
    match (files.first().cloned(), text) {
        (Some(first), _) => {
            std::thread::spawn(move || {
                let bytes = pages.then(|| {
                    let mut bytes = Vec::new();
                    let read = file(&first).open();
                    read.and_then(|mut from| std::io::Read::read_to_end(&mut from, &mut bytes))
                        .ok()?;
                    Some((PAGES_TYPE.to_owned(), bytes))
                });
                let list = || (URI_LIST_MIME.to_owned(), files.join("\r\n").into_bytes());
                drop(bytes.flatten().unwrap_or_else(list));
            });
        }
        (None, Some(text)) => drop((TEXT.to_owned(), text.into_bytes())),
        (None, None) => return 0,
    }
    1
}

#[unsafe(no_mangle)]
extern "system" fn Java_run_prev_Window_ended(_: JNIEnv, _: JClass, taken: jboolean) {
    let action = match MOVED.swap(false, Ordering::Relaxed) {
        _ if taken == 0 => None,
        true => Some(Action::Move),
        false => Some(Action::Copy),
    };
    emit(DragEvent::SourceEnded { action });
}
