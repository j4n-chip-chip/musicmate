//! Platform glue: Android mic permission, iOS audio session.

use crate::AudioError;

/// Result of asking for the microphone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicPermission {
    /// We may record.
    Granted,
    /// The system dialog was shown; ask again after the user answers.
    Asked,
}

/// Ask Android for `RECORD_AUDIO`. Other platforms ask by themselves
/// (iOS shows its dialog the first time the mic opens), so they return `Granted`.
#[cfg(not(target_os = "android"))]
pub fn request_mic_permission() -> Result<MicPermission, AudioError> {
    Ok(MicPermission::Granted)
}

/// Ask Android for `RECORD_AUDIO`.
#[cfg(target_os = "android")]
pub fn request_mic_permission() -> Result<MicPermission, AudioError> {
    use jni::objects::JObject;
    use jni::{Env, JValue, JavaVM, jni_sig, jni_str};

    let ctx = ndk_context::android_context();
    // SAFETY: ndk_context holds the app's JavaVM, set by the Android runtime
    // before any of our code runs, and valid for the whole app lifetime.
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) };
    vm.attach_current_thread(|env: &mut Env<'_>| -> jni::errors::Result<MicPermission> {
        // SAFETY: ndk_context's context is the app's Activity (a global ref
        // owned by the runtime), valid for the whole app lifetime.
        let activity = unsafe { JObject::from_raw(env, ctx.context() as jni::sys::jobject) };
        let name = env.new_string("android.permission.RECORD_AUDIO")?;
        let state = env
            .call_method(
                &activity,
                jni_str!("checkSelfPermission"),
                jni_sig!("(Ljava/lang/String;)I"),
                &[JValue::from(&name)],
            )?
            .i()?;
        if state == 0 {
            return Ok(MicPermission::Granted); // PackageManager.PERMISSION_GRANTED
        }
        let names = env.new_object_array(1, jni_str!("java/lang/String"), &name)?;
        env.call_method(
            &activity,
            jni_str!("requestPermissions"),
            jni_sig!("([Ljava/lang/String;I)V"),
            &[JValue::from(&names), JValue::from(1)],
        )?;
        Ok(MicPermission::Asked)
    })
    .map_err(|e| AudioError::Platform(e.to_string()))
}

/// Buzz the phone for `ms` milliseconds (metronome vibration). Does
/// nothing on computers and iPhone.
// shortcut: iPhone vibration needs Core Haptics; add it when the owner has an iPhone to test.
#[cfg(not(target_os = "android"))]
pub fn vibrate(ms: i64) -> Result<(), AudioError> {
    let _ = ms;
    Ok(())
}

/// Buzz the phone for `ms` milliseconds (needs the VIBRATE permission).
/// Uses alarm-type vibration, which phones do not mute with touch feedback.
#[cfg(target_os = "android")]
pub fn vibrate(ms: i64) -> Result<(), AudioError> {
    use jni::objects::JObject;
    use jni::{Env, JavaVM};

    let ctx = ndk_context::android_context();
    // SAFETY: see request_mic_permission: the runtime's JavaVM, valid for the app's lifetime.
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) };
    vm.attach_current_thread(|env: &mut Env<'_>| -> jni::errors::Result<()> {
        // SAFETY: see request_mic_permission: the app's Activity, valid for its lifetime.
        let activity = unsafe { JObject::from_raw(env, ctx.context() as jni::sys::jobject) };
        let result = buzz(env, &activity, ms);
        if result.is_err() {
            // A Java exception left pending would crash the next JNI call:
            // clear it and report it instead.
            env.exception_catch()?;
        }
        result
    })
    .map_err(|e| AudioError::Platform(e.to_string()))
}

#[cfg(target_os = "android")]
fn buzz(
    env: &mut jni::Env<'_>,
    activity: &jni::objects::JObject<'_>,
    ms: i64,
) -> jni::errors::Result<()> {
    use jni::{JValue, jni_sig, jni_str};

    /// `AudioAttributes.USAGE_ALARM`.
    const USAGE_ALARM: i32 = 4;
    let name = env.new_string("vibrator")?;
    let vibrator = env
        .call_method(
            activity,
            jni_str!("getSystemService"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
            &[JValue::from(&name)],
        )?
        .l()?;
    if vibrator.is_null() {
        return Ok(()); // no vibration motor
    }
    let effect = env
        .call_static_method(
            jni_str!("android/os/VibrationEffect"),
            jni_str!("createOneShot"),
            jni_sig!("(JI)Landroid/os/VibrationEffect;"),
            &[JValue::Long(ms), JValue::Int(-1)], // -1 = default strength
        )?
        .l()?;
    let builder = env.new_object(
        jni_str!("android/media/AudioAttributes$Builder"),
        jni_sig!("()V"),
        &[],
    )?;
    env.call_method(
        &builder,
        jni_str!("setUsage"),
        jni_sig!("(I)Landroid/media/AudioAttributes$Builder;"),
        &[JValue::Int(USAGE_ALARM)],
    )?;
    let attributes = env
        .call_method(
            &builder,
            jni_str!("build"),
            jni_sig!("()Landroid/media/AudioAttributes;"),
            &[],
        )?
        .l()?;
    env.call_method(
        &vibrator,
        jni_str!("vibrate"),
        jni_sig!("(Landroid/os/VibrationEffect;Landroid/media/AudioAttributes;)V"),
        &[JValue::from(&effect), JValue::from(&attributes)],
    )?;
    Ok(())
}

/// Put a file in Android's Downloads folder (Android 10 and later, no
/// permission needed), and with `open` show it in an app the
/// user picks. Gives false if the file is saved but no app could open it. Here because this crate holds the Android glue.
#[cfg(target_os = "android")]
pub fn save_download(name: &str, mime: &str, bytes: &[u8], open: bool) -> Result<bool, AudioError> {
    use jni::objects::JObject;
    use jni::{Env, JavaVM};

    let ctx = ndk_context::android_context();
    // SAFETY: see request_mic_permission: the runtime's JavaVM, valid for the app's lifetime.
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) };
    vm.attach_current_thread(|env: &mut Env<'_>| -> jni::errors::Result<bool> {
        // SAFETY: see request_mic_permission: the app's Activity, valid for its lifetime.
        let activity = unsafe { JObject::from_raw(env, ctx.context() as jni::sys::jobject) };
        let result = download(env, &activity, name, mime, bytes, open);
        if result.is_err() {
            env.exception_catch()?; // as in vibrate
        }
        result
    })
    .map_err(|e| AudioError::Platform(e.to_string()))
}

#[cfg(target_os = "android")]
fn download(
    env: &mut jni::Env<'_>,
    activity: &jni::objects::JObject<'_>,
    name: &str,
    mime: &str,
    bytes: &[u8],
    open: bool,
) -> jni::errors::Result<bool> {
    use jni::{JValue, jni_sig, jni_str};

    let values = env.new_object(
        jni_str!("android/content/ContentValues"),
        jni_sig!("()V"),
        &[],
    )?;
    for (key, value) in [("_display_name", name), ("mime_type", mime)] {
        let (key, value) = (env.new_string(key)?, env.new_string(value)?);
        env.call_method(
            &values,
            jni_str!("put"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
            &[JValue::from(&key), JValue::from(&value)],
        )?;
    }
    let resolver = env
        .call_method(
            activity,
            jni_str!("getContentResolver"),
            jni_sig!("()Landroid/content/ContentResolver;"),
            &[],
        )?
        .l()?;
    let downloads = env
        .get_static_field(
            jni_str!("android/provider/MediaStore$Downloads"),
            jni_str!("EXTERNAL_CONTENT_URI"),
            jni_sig!("Landroid/net/Uri;"),
        )?
        .l()?;
    let file = env
        .call_method(
            &resolver,
            jni_str!("insert"),
            jni_sig!("(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;"),
            &[JValue::from(&downloads), JValue::from(&values)],
        )?
        .l()?;
    let stream = env
        .call_method(
            &resolver,
            jni_str!("openOutputStream"),
            jni_sig!("(Landroid/net/Uri;)Ljava/io/OutputStream;"),
            &[JValue::from(&file)],
        )?
        .l()?;
    let data = env.byte_array_from_slice(bytes)?;
    env.call_method(
        &stream,
        jni_str!("write"),
        jni_sig!("([B)V"),
        &[JValue::from(&data)],
    )?;
    env.call_method(&stream, jni_str!("close"), jni_sig!("()V"), &[])?;
    if !open {
        return Ok(true);
    }
    let shown = view(env, activity, &file, mime);
    if shown.is_err() {
        env.exception_catch()?; // no app for this kind of file
    }
    Ok(shown.is_ok())
}

/// Ask the phone to show a file in another app.
#[cfg(target_os = "android")]
fn view(
    env: &mut jni::Env<'_>,
    activity: &jni::objects::JObject<'_>,
    file: &jni::objects::JObject<'_>,
    mime: &str,
) -> jni::errors::Result<()> {
    use jni::{JValue, jni_sig, jni_str};

    /// `Intent.FLAG_GRANT_READ_URI_PERMISSION`: the other app may read this file.
    const GRANT_READ: i32 = 1;
    let action = env.new_string("android.intent.action.VIEW")?;
    let intent = env.new_object(
        jni_str!("android/content/Intent"),
        jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::from(&action)],
    )?;
    let mime = env.new_string(mime)?;
    env.call_method(
        &intent,
        jni_str!("setDataAndType"),
        jni_sig!("(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::from(file), JValue::from(&mime)],
    )?;
    env.call_method(
        &intent,
        jni_str!("addFlags"),
        jni_sig!("(I)Landroid/content/Intent;"),
        &[JValue::Int(GRANT_READ)],
    )?;
    env.call_method(
        activity,
        jni_str!("startActivity"),
        jni_sig!("(Landroid/content/Intent;)V"),
        &[JValue::from(&intent)],
    )?;
    Ok(())
}

/// iOS: play and record at once, sound from the loudspeaker (not the earpiece).
#[cfg(target_os = "ios")]
pub(crate) fn prepare_session() -> Result<(), AudioError> {
    use objc2_avf_audio::{
        AVAudioSession, AVAudioSessionCategoryOptions, AVAudioSessionCategoryPlayAndRecord,
    };
    // SAFETY: sharedInstance returns Apple's global audio session object, and
    // the category constant is a static NSString exported by AVFAudio.
    unsafe {
        let session = AVAudioSession::sharedInstance();
        let category = AVAudioSessionCategoryPlayAndRecord
            .ok_or_else(|| AudioError::Platform("PlayAndRecord category missing".into()))?;
        session
            .setCategory_withOptions_error(
                category,
                AVAudioSessionCategoryOptions::DefaultToSpeaker,
            )
            .map_err(|e| AudioError::Platform(e.to_string()))?;
        session
            .setActive_error(true)
            .map_err(|e| AudioError::Platform(e.to_string()))?;
    }
    Ok(())
}

#[cfg(not(target_os = "ios"))]
pub(crate) fn prepare_session() -> Result<(), AudioError> {
    Ok(())
}
