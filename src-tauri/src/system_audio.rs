//! The permission to record what the Mac is playing, which meeting notes need.
//! macOS asks for it the first time something starts listening, and has no public
//! way to check it, so the check uses the same private function System Settings does.

use std::ffi::{c_int, c_void};
use std::time::Duration;

use core_foundation::base::TCFType;
use core_foundation::dictionary::CFDictionaryRef;
use core_foundation::string::{CFString, CFStringRef};

use crate::audio;

unsafe extern "C" {
    fn dlopen(path: *const std::ffi::c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const std::ffi::c_char) -> *mut c_void;
}

/// Run as `Wispr Blow --audio-permission`, the app only prints the answer and quits.
pub const CHECK_FLAG: &str = "--audio-permission";

/// "granted", "denied" or "unknown" (never asked, or macOS would not say).
pub fn state() -> &'static str {
    let now = read();
    if now == "granted" {
        return now;
    }
    // A running app can keep getting the old answer after the switch is turned on,
    // so ask again from a new copy of ourselves.
    let fresh = std::env::current_exe()
        .and_then(|exe| std::process::Command::new(exe).arg(CHECK_FLAG).output())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    match fresh.as_deref() {
        Ok("granted") => "granted",
        Ok("denied") => "denied",
        _ => now,
    }
}

/// What macOS tells this process. Settings has two switches that allow the sound:
/// "System Audio Recording Only" and "Screen & System Audio Recording".
pub fn read() -> &'static str {
    let audio = preflight("kTCCServiceAudioCapture");
    if audio == 0 || preflight("kTCCServiceScreenCapture") == 0 {
        "granted"
    } else if audio == 1 {
        "denied"
    } else {
        "unknown"
    }
}

/// 0 granted, 1 denied, 2 unknown.
fn preflight(service: &str) -> c_int {
    unsafe {
        let lib = dlopen(c"/System/Library/PrivateFrameworks/TCC.framework/TCC".as_ptr(), 2);
        if lib.is_null() {
            return 2;
        }
        let function = dlsym(lib, c"TCCAccessPreflight".as_ptr());
        if function.is_null() {
            return 2;
        }
        let preflight: unsafe extern "C" fn(CFStringRef, CFDictionaryRef) -> c_int = std::mem::transmute(function);
        preflight(CFString::new(service).as_concrete_TypeRef(), std::ptr::null())
    }
}

// Async so that starting the second process never stalls the window.
#[tauri::command]
pub async fn system_audio_state() -> String {
    state().into()
}

/// Asks for the permission. The first time, listening for a moment makes macOS show its
/// own question. If it was refused before, macOS will not ask again, so open the setting.
#[tauri::command]
pub fn request_system_audio() {
    if state() == "denied" {
        open_audio_capture_settings();
        return;
    }
    std::thread::spawn(|| {
        if let Ok(recording) = audio::start_system() {
            std::thread::sleep(Duration::from_millis(600));
            drop(recording.stop());
        }
    });
}

#[tauri::command]
pub fn open_audio_capture_settings() {
    let _ = std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AudioCapture")
        .status();
}
