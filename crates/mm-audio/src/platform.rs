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
