use std::path::{Path, PathBuf};

use scramble_system::android as java;
use scramble_system::android::jni::JNIEnv;
use scramble_system::android::jni::errors::Result as Java;
use scramble_system::android::jni::objects::{JObject, JValue};
use scramble_system::files::File;

const READ: i32 = 1;
const WRITE: i32 = 2;
const NO_ACTIVITY: &str = "Android shows prev no more";

/// Calls a method of the resolver's that takes an address and what may be done with it.
fn permission(method: &str, address: &str, flags: i32) -> bool {
    let asked = java::with_context(|env, context| {
        let to_resolver = "()Landroid/content/ContentResolver;";
        let resolver = env.call_method(context, "getContentResolver", to_resolver, &[])?;
        let resolver = resolver.l()?;
        let address = java::uri(env, address)?;
        let what = [JValue::Object(&address), JValue::Int(flags)];
        let asked = java::attempt(env, |env| {
            env.call_method(&resolver, method, "(Landroid/net/Uri;I)V", &what)
        });
        Ok(asked.is_some())
    });
    asked == Some(true)
}

pub fn keep_access(file: &File) -> Option<String> {
    let address = file.address();
    let keeps = |flags| permission("takePersistableUriPermission", &address, flags);
    (address.starts_with("content://") && (keeps(READ | WRITE) || keeps(READ)))
        .then(|| address.into_owned())
}

pub fn regain(access: &str) -> Option<PathBuf> {
    Some(access.into())
}

pub fn let_go(access: &str) {
    permission("releasePersistableUriPermission", access, READ | WRITE);
}

/// The address at which `SharedFile` gives the file to another app.
fn shared<'a>(
    env: &mut JNIEnv<'a>,
    context: &JObject,
    path: &str,
    media_type: &str,
) -> Java<JObject<'a>> {
    let class = java::class(env, context, "run.prev.SharedFile")?;
    let [path, media_type] = [env.new_string(path)?, env.new_string(media_type)?];
    env.call_static_method(
        class,
        "address",
        "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Landroid/net/Uri;",
        &[
            JValue::Object(context),
            JValue::Object(&path),
            JValue::Object(&media_type),
        ],
    )?
    .l()
}

pub fn share(path: &Path, media_type: &str) -> Result<(), String> {
    let (path, media_type) = (path.to_string_lossy().into_owned(), media_type.to_owned());
    let shown = java::on_main(move |env, activity| {
        let to_intent = "(Ljava/lang/String;)Landroid/content/Intent;";
        let address = shared(env, activity, &path, &media_type)?;
        let sends = java::intent(env, "android.intent.action.SEND")?;
        let media_type = env.new_string(media_type)?;
        env.call_method(&sends, "setType", to_intent, &[JValue::Object(&media_type)])?;
        let extra = env.new_string("android.intent.extra.STREAM")?;
        env.call_method(
            &sends,
            "putExtra",
            "(Ljava/lang/String;Landroid/os/Parcelable;)Landroid/content/Intent;",
            &[JValue::Object(&extra), JValue::Object(&address)],
        )?;
        // The chooser shows the file, which it may read only through this.
        let name = env.new_string("")?;
        let clip = env
            .call_static_method(
                "android/content/ClipData",
                "newRawUri",
                "(Ljava/lang/CharSequence;Landroid/net/Uri;)Landroid/content/ClipData;",
                &[JValue::Object(&name), JValue::Object(&address)],
            )?
            .l()?;
        let to_nothing = "(Landroid/content/ClipData;)V";
        env.call_method(&sends, "setClipData", to_nothing, &[JValue::Object(&clip)])?;
        let to_flags = "(I)Landroid/content/Intent;";
        env.call_method(&sends, "addFlags", to_flags, &[JValue::Int(READ)])?;
        let chooser = env
            .call_static_method(
                "android/content/Intent",
                "createChooser",
                "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;",
                &[JValue::Object(&sends), JValue::Object(&JObject::null())],
            )?
            .l()?;
        let to_nothing = "(Landroid/content/Intent;)V";
        let chooser = [JValue::Object(&chooser)];
        env.call_method(activity, "startActivity", to_nothing, &chooser)?;
        Ok(())
    });
    shown.then_some(()).ok_or_else(|| NO_ACTIVITY.to_owned())
}

/// Puts files in a folder of Downloads' that the person finds; false before Android 10, which has no such way.
pub fn keep_several(files: &[(PathBuf, &str)]) -> Result<bool, String> {
    if java::sdk() < 29 {
        return Ok(false);
    }
    for (path, media_type) in files {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let address = java::with_context(|env, context| {
            let values = env.new_object("android/content/ContentValues", "()V", &[])?;
            for (column, value) in [
                ("_display_name", &*name),
                ("mime_type", media_type),
                ("relative_path", super::SEVERAL),
            ] {
                let [column, value] = [env.new_string(column)?, env.new_string(value)?];
                env.call_method(
                    &values,
                    "put",
                    "(Ljava/lang/String;Ljava/lang/String;)V",
                    &[JValue::Object(&column), JValue::Object(&value)],
                )?;
            }
            let to_resolver = "()Landroid/content/ContentResolver;";
            let resolver = env.call_method(context, "getContentResolver", to_resolver, &[])?;
            let resolver = resolver.l()?;
            let downloads = java::uri(env, "content://media/external/downloads")?;
            let made = env.call_method(
                &resolver,
                "insert",
                "(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;",
                &[JValue::Object(&downloads), JValue::Object(&values)],
            )?;
            let made = made.l()?;
            java::said(env, &made)
        });
        let file = File {
            path: address
                .flatten()
                .ok_or("Android made no file in Downloads")?
                .into(),
            name: None,
            size: None,
            media_type: None,
        };
        std::fs::File::open(path)
            .and_then(|mut from| std::io::copy(&mut from, &mut file.write()?))
            .map_err(|error| error.to_string())?;
    }
    Ok(true)
}

pub fn print(path: &Path, title: &str) -> Result<(), String> {
    let (path, title) = (path.to_string_lossy().into_owned(), title.to_owned());
    let shown = java::on_main(move |env, activity| {
        let class = java::class(env, activity, "run.prev.PrintedFile")?;
        let [path, title] = [env.new_string(path)?, env.new_string(title)?];
        let what = [
            JValue::Object(activity),
            JValue::Object(&path),
            JValue::Object(&title),
        ];
        let to_nothing = "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)V";
        env.call_static_method(class, "print", to_nothing, &what)?;
        Ok(())
    });
    shown.then_some(()).ok_or_else(|| NO_ACTIVITY.to_owned())
}
