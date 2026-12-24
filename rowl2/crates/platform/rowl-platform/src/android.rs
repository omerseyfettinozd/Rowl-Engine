//! What only Android has.
#![allow(unsafe_code)]

use std::ffi::{CString, c_void};
use std::fs::File;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

pub use winit::platform::android::activity::AndroidApp;
use winit::platform::android::activity::ndk_sys::ANativeActivity;

use jni::objects::{JObject, JValue};
use jni::{Env, JavaVM, jni_sig, jni_str};

use crate::FileSource;

/// A file that was put into the program (`assets/` of the APK), read where it lies. It must not be
/// compressed there.
pub fn packed_file(app: &AndroidApp, name: &str) -> io::Result<FileSource> {
    let name = CString::new(name)?;
    let asset = app.asset_manager().open(&name);
    let asset = asset.ok_or(io::ErrorKind::NotFound)?;
    let place = asset.open_file_descriptor()?;
    let (start, length) = (place.offset as u64, place.size as u64);
    Ok(FileSource::part(File::from(place.fd), start, length))
}

/// Lets the player pass a text on, with whatever program they like.
pub fn share(app: &AndroidApp, text: &str) -> Result<(), jni::errors::Error> {
    // SAFETY: this is the machine that runs the activity; it lives as long as the process.
    let machine = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let activity = app.activity_as_ptr();
    machine.attach_current_thread(|env: &mut Env<'_>| {
        // SAFETY: the activity lives until the process ends (`rowl_create`), and nothing here
        // deletes a reference that belongs to it.
        let activity = unsafe { JObject::from_raw(env, activity.cast()) };
        let activity = std::mem::ManuallyDrop::new(activity);
        let intent = jni_str!("android/content/Intent");
        let send = env.new_string("android.intent.action.SEND")?;
        let send = env.new_object(
            intent,
            jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::Object(&send)],
        )?;
        let kind = env.new_string("text/plain")?;
        env.call_method(
            &send,
            jni_str!("setType"),
            jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
            &[JValue::Object(&kind)],
        )?;
        let (name, text) = (
            env.new_string("android.intent.extra.TEXT")?,
            env.new_string(text)?,
        );
        env.call_method(
            &send,
            jni_str!("putExtra"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;"),
            &[JValue::Object(&name), JValue::Object(&text)],
        )?;
        let choose = env.call_static_method(
            intent,
            jni_str!("createChooser"),
            jni_sig!("(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;"),
            &[JValue::Object(&send), JValue::Object(&JObject::null())],
        )?;
        let choose = choose.l()?;
        env.call_method(
            &*activity,
            jni_str!("startActivity"),
            jni_sig!("(Landroid/content/Intent;)V"),
            &[JValue::Object(&choose)],
        )?;
        Ok(())
    })
}

/// What Android calls when it makes the activity: the manifest names it in
/// `android.app.func_name`. It starts the program as usual, but the process ends together with
/// the activity. The system would keep it for the next start, but the window library can neither
/// tell that the activity is over nor start a second time: the phone would wait for it and the
/// next start would show nothing.
///
/// The window is gone before the activity ends, so an application that keeps what matters in
/// [`WindowApp::closed`](crate::window::WindowApp::closed) loses nothing.
// SAFETY: no other function has this name.
#[unsafe(no_mangle)]
unsafe extern "C" fn rowl_create(activity: *mut ANativeActivity, saved: *mut c_void, size: usize) {
    unsafe extern "C" {
        fn ANativeActivity_onCreate(
            activity: *mut ANativeActivity,
            saved: *mut c_void,
            size: usize,
        );
        fn _exit(code: i32) -> !;
    }
    unsafe extern "C" fn over(_: *mut ANativeActivity) {
        // SAFETY: it may be called from any thread at any time. Unlike `exit` it does not take
        // things apart that other threads still use.
        unsafe { _exit(0) }
    }
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::Relaxed) {
        // A second activity comes before the first one ends. The system starts it once more in
        // a process of its own.
        // SAFETY: as in `over`.
        unsafe { _exit(0) }
    }
    // SAFETY: these are what the system gave for this very function. The activity and the table
    // of its functions live until `onDestroy`; both are used only by this thread of the system.
    unsafe {
        ANativeActivity_onCreate(activity, saved, size);
        (*(*activity).callbacks).onDestroy = Some(over);
    }
}
