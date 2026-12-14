//! Types text into the focused app: put it on the clipboard, press Cmd+V,
//! then put the old clipboard text back.

use std::thread::sleep;
use std::time::Duration;

use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};

const KEY_V: u16 = 9;
const KEY_C: u16 = 8;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

/// macOS only lets trusted apps press keys in other apps.
pub fn can_paste() -> bool {
    unsafe { AXIsProcessTrusted() }
}

pub fn open_accessibility_settings() {
    let _ = std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
        .status();
}

pub fn paste(text: &str) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    let previous = clipboard.get_text().ok();
    clipboard.set_text(text).map_err(|e| e.to_string())?;
    if !can_paste() {
        return Err("Text is on the clipboard (press Cmd+V). Allow Device Control and Data Access to paste automatically.".into());
    }
    sleep(Duration::from_millis(60));
    press_cmd(KEY_V)?;
    // Give the target app time to read the clipboard before restoring it.
    sleep(Duration::from_millis(400));
    if let Some(previous) = previous {
        let _ = clipboard.set_text(previous);
    }
    Ok(())
}

/// The text selected in the app in front, found by copying it. The clipboard is
/// put back as it was.
pub fn selection() -> Option<String> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    let previous = clipboard.get_text().ok();
    clipboard.set_text("").ok()?;
    let copied = press_cmd(KEY_C).ok().and_then(|()| {
        sleep(Duration::from_millis(150));
        clipboard.get_text().ok()
    });
    let _ = clipboard.set_text(previous.unwrap_or_default());
    // Code editors copy the whole line when nothing is selected.
    copied.filter(|t| !t.trim().is_empty() && !(t.ends_with('\n') && t.lines().count() == 1))
}

fn press_cmd(key: u16) -> Result<(), String> {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
        .map_err(|_| "Could not create a keyboard event")?;
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.clone(), key, down)
            .map_err(|_| "Could not create a keyboard event")?;
        event.set_flags(CGEventFlags::CGEventFlagCommand);
        event.post(CGEventTapLocation::HID);
    }
    Ok(())
}
