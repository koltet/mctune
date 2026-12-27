//! What the UI needs from Android, through JNI where the NDK has no call for it.
use crate::{OnFront, Platform};
use android_activity::{AndroidApp, WindowManagerFlags};
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, JNI_TRUE};
use jni::{errors::Result, JNIEnv, NativeMethod};
use std::sync::OnceLock;

/// Runs `f` with the activity; a Java exception is cleared and becomes None.
fn with_activity<T>(app: &AndroidApp, f: impl FnOnce(&mut JNIEnv, &JObject) -> Result<T>) -> Option<T> {
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as _) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr() as _) };
    let result = env.with_local_frame(128, |env| f(env, &activity));
    if result.is_err() {
        let _ = env.exception_clear();
    }
    result.ok()
}

pub fn platform(app: &AndroidApp) -> Platform {
    let (mic, insets, leave, updates, window, life) = (app.clone(), app.clone(), app.clone(), app.clone(), app.clone(), app.clone());
    let tuning = app.internal_data_path().map(|dir| dir.join("tuning"));
    // Its presence turns the focus on strings off.
    let unfocused = app.internal_data_path().map(|dir| dir.join("hear-everything"));
    Platform {
        font_scale: with_activity(app, font_scale).unwrap_or(1.0),
        font: std::fs::read("/system/fonts/Roboto-Regular.ttf").ok(),
        mic_permission: Box::new(move |request| with_activity(&mic, |env, a| mic_permission(env, a, request)).unwrap_or(false)),
        content: Box::new(move || {
            let r = insets.content_rect();
            (r.bottom > r.top).then_some((r.top as f32, r.bottom as f32))
        }),
        leave: Box::new(move || {
            with_activity(&leave, |env, a| env.call_method(a, "moveTaskToBack", "(Z)Z", &[JValue::Bool(1)]).map(|_| ()));
        }),
        auto_update: auto_update(app),
        set_auto_update: Box::new(move |on| {
            if let Some(off) = updates_off(&updates) {
                let _ = if on { std::fs::remove_file(off) } else { std::fs::write(off, "") };
            }
            update(&updates);
            auto_update(&updates)
        }),
        focus: !unfocused.as_ref().is_some_and(|file| file.exists()),
        save_focus: Box::new(move |on| {
            if let Some(file) = &unfocused {
                let _ = if on { std::fs::remove_file(file) } else { std::fs::write(file, "") };
            }
        }),
        tuning: tuning.as_ref().and_then(|file| std::fs::read_to_string(file).ok()),
        save_tuning: Box::new(move |text| {
            if let Some(file) = &tuning {
                let _ = std::fs::write(file, text);
            }
        }),
        keep_awake: Box::new(move |on| {
            let flag = WindowManagerFlags::KEEP_SCREEN_ON;
            let (add, remove) = if on { (flag, WindowManagerFlags::empty()) } else { (WindowManagerFlags::empty(), flag) };
            window.set_window_flags(add, remove);
        }),
        on_front: Box::new(move |call| {
            if FRONT.set(call).is_ok() {
                with_activity(&life, watch_life);
            }
        }),
    }
}

static FRONT: OnceLock<OnFront> = OnceLock::new();

extern "system" fn front(_: JNIEnv, _: JClass, front: jboolean) {
    if let Some(call) = FRONT.get() {
        call(front == JNI_TRUE);
    }
}

fn watch_life(env: &mut JNIEnv, activity: &JObject) -> Result<()> {
    let class = load(env, activity, "com.koltet.mctune.Life")?;
    env.register_native_methods(&class, &[NativeMethod { name: "front".into(), sig: "(Z)V".into(), fn_ptr: front as *mut _ }])?;
    env.call_static_method(&class, "watch", "(Landroid/app/Activity;)V", &[JValue::Object(activity)])?;
    Ok(())
}

/// A class from the `java` folder, which build.rs compiles.
fn load<'a>(env: &mut JNIEnv<'a>, activity: &JObject, name: &str) -> Result<JClass<'a>> {
    static LOADER: OnceLock<GlobalRef> = OnceLock::new();
    if LOADER.get().is_none() {
        let dex = env.byte_array_from_slice(include_bytes!(concat!(env!("OUT_DIR"), "/classes.dex")))?;
        let dex = env.call_static_method("java/nio/ByteBuffer", "wrap", "([B)Ljava/nio/ByteBuffer;", &[JValue::Object(&dex)])?.l()?;
        let parent = env.call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?.l()?;
        let loader = env.new_object(
            "dalvik/system/InMemoryDexClassLoader",
            "(Ljava/nio/ByteBuffer;Ljava/lang/ClassLoader;)V",
            &[JValue::Object(&dex), JValue::Object(&parent)],
        )?;
        let _ = LOADER.set(env.new_global_ref(loader)?);
    }
    let name = env.new_string(name)?;
    let class = env.call_method(LOADER.get().unwrap(), "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;", &[JValue::Object(&name)])?.l()?;
    Ok(class.into())
}

/// The file whose presence turns auto-update off. Updater.java looks for it too.
fn updates_off(app: &AndroidApp) -> Option<std::path::PathBuf> {
    Some(app.internal_data_path()?.join("no-auto-update"))
}

fn auto_update(app: &AndroidApp) -> bool {
    !updates_off(app).is_some_and(|off| off.exists())
}

/// With auto-update on, looks for a newer release and installs it, on a thread of its own. Once per launch:
/// any failure waits for the next.
pub fn update(app: &AndroidApp) {
    static STARTED: std::sync::Once = std::sync::Once::new();
    if auto_update(app) {
        STARTED.call_once(|| {
            let app = app.clone();
            std::thread::spawn(move || with_activity(&app, install_newer));
        });
    }
}

fn install_newer(env: &mut JNIEnv, activity: &JObject) -> Result<()> {
    let activity = env.new_local_ref(activity)?; // the download may outlive the app's own reference
    let class = load(env, &activity, "com.koltet.mctune.Updater")?;
    let tag = JString::from(env.call_static_method(&class, "latest", "()Ljava/lang/String;", &[])?.l()?);
    let latest: String = env.get_string(&tag)?.into();
    if crate::newer(&latest, env!("CARGO_PKG_VERSION")) {
        let updater = env.new_object(&class, "(Landroid/app/Activity;)V", &[JValue::Object(&activity)])?;
        env.call_method(&updater, "install", "(Ljava/lang/String;)V", &[JValue::Object(&tag)])?;
    }
    Ok(())
}

fn mic_permission(env: &mut JNIEnv, activity: &JObject, request: bool) -> Result<bool> {
    let perm = env.new_string("android.permission.RECORD_AUDIO")?;
    let granted = env.call_method(activity, "checkSelfPermission", "(Ljava/lang/String;)I", &[JValue::Object(&perm)])?.i()? == 0;
    if !granted && request {
        let perms = env.new_object_array(1, "java/lang/String", &perm)?;
        env.call_method(activity, "requestPermissions", "([Ljava/lang/String;I)V", &[JValue::Object(&perms), JValue::Int(1)])?;
    }
    Ok(granted)
}

/// The user's text size setting.
fn font_scale(env: &mut JNIEnv, activity: &JObject) -> Result<f32> {
    let res = env.call_method(activity, "getResources", "()Landroid/content/res/Resources;", &[])?.l()?;
    let config = env.call_method(&res, "getConfiguration", "()Landroid/content/res/Configuration;", &[])?.l()?;
    env.get_field(&config, "fontScale", "F")?.f()
}
