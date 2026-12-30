//! What only Android has.
#![allow(unsafe_code)]

use std::error::Error;
use std::ffi::{CString, c_void};
use std::fs::File;
use std::io::{self, Read};
use std::os::fd::{FromRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, Ordering};

pub use winit::platform::android::activity::AndroidApp;
use winit::platform::android::activity::ndk_sys::ANativeActivity;

use jni::objects::{JObject, JValue};
use jni::{Env, JavaVM, jni_sig, jni_str};

use crate::{FileSource, RandomRead};

/// More does not fit into the memory of a phone.
const MAX_SENT: u64 = 256 << 20;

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

/// Takes the whole screen: the bars of the system come back for a moment when somebody swipes from
/// the edge. Other programs and the keyboard end it, so it is asked for whenever the game is in
/// front again.
pub(crate) fn whole_screen(app: &AndroidApp) {
    // The names in `android.view.View`: IMMERSIVE_STICKY, FULLSCREEN, HIDE_NAVIGATION, and the
    // same places for what is drawn whether the bars are there or not.
    const LOOK: i32 = 0x1000 | 0x4 | 0x2 | 0x100 | 0x200 | 0x400;
    let of = app.clone();
    // Views may only be touched where they were made.
    app.run_on_java_main_thread(Box::new(move || {
        // SAFETY: as in `share`.
        let machine = unsafe { JavaVM::from_raw(of.vm_as_ptr().cast()) };
        let activity = of.activity_as_ptr();
        let done = machine.attach_current_thread(|env: &mut Env<'_>| {
            // SAFETY: as in `share`.
            let activity = unsafe { JObject::from_raw(env, activity.cast()) };
            let activity = std::mem::ManuallyDrop::new(activity);
            let window = env.call_method(
                &*activity,
                jni_str!("getWindow"),
                jni_sig!("()Landroid/view/Window;"),
                &[],
            )?;
            let view = env.call_method(
                &window.l()?,
                jni_str!("getDecorView"),
                jni_sig!("()Landroid/view/View;"),
                &[],
            )?;
            env.call_method(
                &view.l()?,
                jni_str!("setSystemUiVisibility"),
                jni_sig!("(I)V"),
                &[JValue::Int(LOOK)],
            )?;
            Ok::<_, jni::errors::Error>(())
        });
        if let Err(error) = done {
            tracing::warn!(%error, "the bars of the system stay");
        }
    }));
}

/// Lets a program that reads the screen aloud ask what there is in the view of the activity.
pub(crate) fn reader(
    app: &AndroidApp,
    look: impl accesskit::ActivationHandler + Send + 'static,
    ask: impl accesskit::ActionHandler + Send + 'static,
) -> Result<accesskit_android::InjectingAdapter, jni::errors::Error> {
    /// `android.R.id.content`: the view that holds that of the activity.
    const CONTENT: i32 = 0x0102_0002;
    // SAFETY: as in `share`.
    let machine = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let activity = app.activity_as_ptr();
    machine.attach_current_thread(|env: &mut Env<'_>| {
        // SAFETY: as in `share`.
        let activity = unsafe { JObject::from_raw(env, activity.cast()) };
        let activity = std::mem::ManuallyDrop::new(activity);
        let view = env.call_method(
            &*activity,
            jni_str!("findViewById"),
            jni_sig!("(I)Landroid/view/View;"),
            &[JValue::Int(CONTENT)],
        )?;
        let view = view.l()?;
        if view.is_null() {
            return Err(jni::errors::Error::NullPtr("the view of the activity"));
        }
        Ok(accesskit_android::InjectingAdapter::new(
            env, &view, look, ask,
        ))
    })
}

/// The file that the player opened with this program, if that is how it was started.
pub fn opened_with(app: &AndroidApp) -> Result<Option<Box<dyn RandomRead>>, Box<dyn Error>> {
    // The system starts the program with the same file again when somebody comes back to it.
    const FROM_HISTORY: i32 = 0x0010_0000;
    // SAFETY: as in `share`.
    let machine = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let activity = app.activity_as_ptr();
    let file = machine.attach_current_thread(|env: &mut Env<'_>| {
        // SAFETY: as in `share`.
        let activity = unsafe { JObject::from_raw(env, activity.cast()) };
        let activity = std::mem::ManuallyDrop::new(activity);
        let intent = env.call_method(
            &*activity,
            jni_str!("getIntent"),
            jni_sig!("()Landroid/content/Intent;"),
            &[],
        )?;
        let intent = intent.l()?;
        if intent.is_null() {
            return Ok(None);
        }
        let flags = env.call_method(&intent, jni_str!("getFlags"), jni_sig!("()I"), &[])?;
        let place = env.call_method(
            &intent,
            jni_str!("getData"),
            jni_sig!("()Landroid/net/Uri;"),
            &[],
        )?;
        let place = place.l()?;
        if flags.i()? & FROM_HISTORY != 0 || place.is_null() {
            return Ok(None);
        }
        // Anything else would be a file of this program itself, or nothing that a player chose.
        let scheme = env.call_method(
            &place,
            jni_str!("getScheme"),
            jni_sig!("()Ljava/lang/String;"),
            &[],
        )?;
        let scheme = scheme.l()?;
        let content = env.new_string("content")?;
        let is_content = env.call_method(
            &content,
            jni_str!("equals"),
            jni_sig!("(Ljava/lang/Object;)Z"),
            &[JValue::Object(&scheme)],
        )?;
        if !is_content.z()? {
            return Ok(None);
        }
        let files = env.call_method(
            &*activity,
            jni_str!("getContentResolver"),
            jni_sig!("()Landroid/content/ContentResolver;"),
            &[],
        )?;
        let files = files.l()?;
        let reading = env.new_string("r")?;
        let file = env.call_method(
            &files,
            jni_str!("openFileDescriptor"),
            jni_sig!("(Landroid/net/Uri;Ljava/lang/String;)Landroid/os/ParcelFileDescriptor;"),
            &[JValue::Object(&place), JValue::Object(&reading)],
        )?;
        let file = file.l()?;
        if file.is_null() {
            return Ok(None);
        }
        let file = env.call_method(&file, jni_str!("detachFd"), jni_sig!("()I"), &[])?;
        Ok::<_, jni::errors::Error>(Some(file.i()?))
    })?;
    let Some(file) = file else {
        return Ok(None);
    };
    if file < 0 {
        return Err(io::Error::from(io::ErrorKind::NotFound).into());
    }
    // SAFETY: `detachFd` gives the open file away; nobody else closes it.
    let mut file = File::from(unsafe { OwnedFd::from_raw_fd(file) });
    let about = file.metadata()?;
    if about.is_file() {
        return Ok(Some(Box::new(FileSource::part(file, 0, about.len()))));
    }
    // Some programs send the content piece by piece.
    let mut all = Vec::new();
    let mut sent = Read::by_ref(&mut file).take(MAX_SENT + 1);
    sent.read_to_end(&mut all)?;
    if all.len() as u64 > MAX_SENT {
        return Err(io::Error::from(io::ErrorKind::FileTooLarge).into());
    }
    Ok(Some(Box::new(all)))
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
