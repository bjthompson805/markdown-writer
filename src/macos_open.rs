// macOS delivers "open this file" requests (Finder double-click, drag onto
// the Dock icon, "Open With…") as an Apple Event, converted by AppKit into a
// call to `-[delegate application:openFile:]` / `application:openURLs:`.
// winit's `NSApplicationDelegate` implements neither, so with
// `CFBundleDocumentTypes` declared in Info.plist (needed for the file
// association itself), AppKit's default document-opening machinery kicks in,
// finds no matching `NSDocument` subclass, and shows "<app> cannot open
// files in the "<ext>" format" instead of ever reaching our code.
//
// winit deliberately owns the delegate and panics if it's replaced, so
// instead we add the two methods directly onto its already-registered
// class via the Objective-C runtime - `class_addMethod` works on live,
// already-registered classes, not just ones under construction.
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{class, ffi, msg_send, sel};
use std::ffi::CStr;
use std::path::PathBuf;
use std::sync::Mutex;

static PENDING: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Patches whatever `NSApplicationDelegate` is currently installed on
/// `NSApp` so it responds to the file-open Apple Events. Must run on the
/// main thread, after `NSApp` and its delegate exist (i.e. after building
/// the winit event loop) but before the event loop actually runs - AppKit
/// dispatches the launch-time "open documents" event as part of starting
/// up, so patching from inside eframe's app-creator closure (which only
/// runs once that startup sequence is already underway) is too late.
pub fn install() {
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if app.is_null() {
            return;
        }
        let delegate: *mut AnyObject = msg_send![app, delegate];
        if delegate.is_null() {
            return;
        }
        let class = ffi::object_getClass(delegate.cast::<AnyObject>()) as *mut AnyClass;
        if class.is_null() {
            return;
        }

        let open_file_imp: Imp = std::mem::transmute::<
            extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut AnyObject) -> Bool,
            Imp,
        >(application_open_file);
        ffi::class_addMethod(
            class,
            sel!(application:openFile:),
            open_file_imp,
            c"c@:@@".as_ptr(),
        );

        let open_urls_imp: Imp = std::mem::transmute::<
            extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut AnyObject),
            Imp,
        >(application_open_urls);
        ffi::class_addMethod(
            class,
            sel!(application:openURLs:),
            open_urls_imp,
            c"v@:@@".as_ptr(),
        );
    }
}

/// Takes the most recently received file path, if a file-open event has
/// arrived since the last call. Meant to be polled once per frame.
pub fn take_pending_path() -> Option<PathBuf> {
    PENDING.lock().unwrap().take()
}

extern "C-unwind" fn application_open_file(
    _this: *mut AnyObject,
    _cmd: Sel,
    _sender: *mut AnyObject,
    filename: *mut AnyObject,
) -> Bool {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if let Some(path) = unsafe { nsstring_to_path(filename) } {
            *PENDING.lock().unwrap() = Some(path);
        }
    }));
    // Always report success: returning NO tells AppKit *we* failed to open
    // the file, which makes it fall back to the same "cannot open" dialog
    // this exists to avoid. Any real failure is shown inside our own window.
    Bool::YES
}

extern "C-unwind" fn application_open_urls(
    _this: *mut AnyObject,
    _cmd: Sel,
    _sender: *mut AnyObject,
    urls: *mut AnyObject,
) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        let first: *mut AnyObject = msg_send![urls, firstObject];
        if first.is_null() {
            return;
        }
        let is_file_url: Bool = msg_send![first, isFileURL];
        if !is_file_url.as_bool() {
            return;
        }
        let path_str: *mut AnyObject = msg_send![first, path];
        if let Some(path) = nsstring_to_path(path_str) {
            *PENDING.lock().unwrap() = Some(path);
        }
    }));
}

unsafe fn nsstring_to_path(ns_string: *mut AnyObject) -> Option<PathBuf> {
    if ns_string.is_null() {
        return None;
    }
    let utf8: *const std::ffi::c_char = unsafe { msg_send![ns_string, UTF8String] };
    if utf8.is_null() {
        return None;
    }
    let s = unsafe { CStr::from_ptr(utf8) }
        .to_string_lossy()
        .into_owned();
    Some(PathBuf::from(s))
}
