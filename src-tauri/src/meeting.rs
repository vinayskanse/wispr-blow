//! Notices that another app is using the microphone, which usually means a call,
//! and offers to take notes. It only asks macOS who is listening; nothing is recorded.

use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::time::{Duration, Instant};

use core_foundation::base::TCFType;
use core_foundation::string::{CFString, CFStringRef};
use tauri::{AppHandle, Manager};

use crate::settings::Settings;
use crate::{calendar, notetaker, prompt};

/// The mic must be held this long, so that a quick voice message does not count.
const HOLD: Duration = Duration::from_secs(6);
/// An app already asked about may drop the mic this briefly, as when headphones connect.
const GRACE: Duration = Duration::from_secs(3);

/// Apps and system services that use the mic for something other than a meeting,
/// matched against the start of the bundle id, whatever the capitals. FaceTime is heard through
/// `com.apple.avconferenced`, so Apple's processes cannot be ignored as a whole.
const IGNORED: &[&str] = &[
    "com.wisprblow.",
    // Siri, dictation, Voice Control and sound recognition.
    "com.apple.corespeech",
    "com.apple.assistant",
    "com.apple.siri",
    "com.apple.speech",
    "com.apple.SpeechRecognitionCore",
    "com.apple.DictationIM",
    "com.apple.VoiceControl",
    "com.apple.accessibility.heard",
    // Recording something is not a meeting.
    "com.apple.VoiceMemos",
    // Other dictation apps.
    "com.electron.wispr-flow",
    "com.superduper.superwhisper",
    "com.prakashjoshipax.VoiceInk",
    "com.electron.aqua-voice",
    "com.pais.handy",
];

fn ignored(app: &str) -> bool {
    let app = app.to_lowercase();
    IGNORED.iter().any(|start| app.starts_with(&start.to_lowercase()))
}

struct Held {
    since: Instant,
    seen: Instant,
    /// Asked about, or already being recorded: do not ask again until it lets go.
    asked: bool,
}

/// Which apps have the mic, and which of them need no more asking.
#[derive(Default)]
struct Watch {
    held: HashMap<String, Held>,
}

impl Watch {
    fn update(&mut self, now: Instant, apps: &[String]) {
        for app in apps.iter().filter(|a| !ignored(a)) {
            self.held.entry(app.clone()).or_insert(Held { since: now, seen: now, asked: false }).seen = now;
        }
        self.held.retain(|_, h| h.seen == now || (h.asked && now.duration_since(h.seen) <= GRACE));
    }

    fn in_use(&self) -> bool {
        !self.held.is_empty()
    }

    /// True when some app has had the mic long enough and has not been asked about.
    fn due(&self, now: Instant) -> bool {
        self.held.values().any(|h| !h.asked && h.seen == now && now.duration_since(h.since) >= HOLD)
    }

    fn answered(&mut self) {
        self.held.values_mut().for_each(|h| h.asked = true);
    }
}

/// Looks once a second for as long as the app runs.
pub fn watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut watch = Watch::default();
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let now = Instant::now();
            let enabled = app.state::<Settings>().meeting_notes.get();
            if enabled {
                watch.update(now, &mic_users());
            } else {
                watch = Watch::default();
            }
            let state = notetaker::state(&app);
            if !watch.in_use() || state == "recording" {
                prompt::clear(&app, "meeting");
            }
            // A call the calendar has just asked about needs no second card.
            if state == "recording" || calendar::asked(&app) {
                watch.answered();
            } else if state == "idle" && watch.due(now) && prompt::offer(&app, card()) {
                watch.answered();
            }
        }
    });
}

fn card() -> prompt::Prompt {
    prompt::Prompt {
        kind: "meeting",
        title: "Looks like you're in a meeting".into(),
        text: "Take notes with Wispr Blow?".into(),
        yes: "Take notes",
        no: "Not now",
        meeting: 0,
    }
}

#[repr(C)]
struct Address {
    selector: u32,
    scope: u32,
    element: u32,
}

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyDataSize(object: u32, address: *const Address, qualifier_size: u32, qualifier: *const c_void, size: *mut u32) -> i32;
    fn AudioObjectGetPropertyData(object: u32, address: *const Address, qualifier_size: u32, qualifier: *const c_void, size: *mut u32, data: *mut c_void) -> i32;
}

unsafe extern "C" {
    fn proc_pidinfo(pid: c_int, flavor: c_int, arg: u64, buffer: *mut c_void, size: c_int) -> c_int;
}

/// The address of a property, named by its four letters in AudioHardware.h.
fn address(selector: &[u8; 4]) -> Address {
    Address { selector: u32::from_be_bytes(*selector), scope: u32::from_be_bytes(*b"glob"), element: 0 }
}

/// Reads a property of a fixed size, or nothing if this macOS does not have it.
fn read<T: Default>(object: u32, selector: &[u8; 4]) -> Option<T> {
    let mut value = T::default();
    let mut size = size_of::<T>() as u32;
    let status = unsafe {
        AudioObjectGetPropertyData(object, &address(selector), 0, std::ptr::null(), &mut size, (&raw mut value).cast())
    };
    (status == 0).then_some(value)
}

/// The processes using audio. Empty before macOS 14.4, which cannot say.
fn processes() -> Vec<u32> {
    // 1 is the system as a whole.
    let list = address(b"prs#");
    let mut size = 0;
    if unsafe { AudioObjectGetPropertyDataSize(1, &list, 0, std::ptr::null(), &mut size) } != 0 {
        return Vec::new();
    }
    let mut ids = vec![0u32; size as usize / 4];
    if unsafe { AudioObjectGetPropertyData(1, &list, 0, std::ptr::null(), &mut size, ids.as_mut_ptr().cast()) } != 0 {
        return Vec::new();
    }
    ids.truncate(size as usize / 4);
    ids
}

fn parent(pid: i32) -> Option<i32> {
    // `proc_bsdshortinfo` is 64 bytes, and the parent's id is its second number.
    let mut info = [0i32; 16];
    let read = unsafe { proc_pidinfo(pid, 13, 0, info.as_mut_ptr().cast(), 64) };
    (read == 64).then_some(info[1])
}

/// True for this process and anything it started.
fn ours(mut pid: i32) -> bool {
    let own = std::process::id() as i32;
    while pid > 1 {
        if pid == own {
            return true;
        }
        let Some(next) = parent(pid) else { break };
        pid = next;
    }
    false
}

/// The bundle id of a process, or its number if it has none.
fn name(object: u32, pid: i32) -> String {
    // The string comes back retained, so wrapping it releases it.
    read::<usize>(object, b"pbid")
        .filter(|&string| string != 0)
        .map(|string| unsafe { CFString::wrap_under_create_rule(string as CFStringRef) }.to_string())
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| format!("process {pid}"))
}

/// The other apps that are using the microphone now.
fn mic_users() -> Vec<String> {
    processes()
        .into_iter()
        .filter(|&object| read::<u32>(object, b"piri").is_some_and(|running| running != 0))
        .filter_map(|object| {
            let pid = read::<i32>(object, b"ppid")?;
            (!ours(pid)).then(|| name(object, pid))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the watch over one app list per second and returns the seconds it asked in.
    fn asks(seconds: &[&[&str]]) -> Vec<usize> {
        let start = Instant::now();
        let mut watch = Watch::default();
        let mut asked = Vec::new();
        for (second, apps) in seconds.iter().enumerate() {
            let now = start + Duration::from_secs(second as u64);
            watch.update(now, &apps.iter().map(|a| a.to_string()).collect::<Vec<_>>());
            if watch.due(now) {
                watch.answered();
                asked.push(second);
            }
        }
        asked
    }

    const ZOOM: &[&str] = &["us.zoom.xos"];
    const NONE: &[&str] = &[];

    #[test]
    fn asks_once_after_the_mic_is_held_a_while() {
        assert_eq!(asks(&[ZOOM; 60]), [6]);
    }

    #[test]
    fn short_use_and_dictation_are_ignored() {
        assert!(asks(&[ZOOM, ZOOM, ZOOM, ZOOM, ZOOM, NONE, ZOOM, ZOOM, ZOOM]).is_empty());
        let dictating: &[&str] = &["com.apple.CoreSpeech", "com.electron.wispr-flow.helper", "com.wisprblow.app"];
        assert!(asks(&[dictating; 20]).is_empty());
    }

    #[test]
    fn asks_again_only_after_the_mic_is_released() {
        let blip = [&[ZOOM; 10][..], &[NONE; 2], &[ZOOM; 10]].concat();
        assert_eq!(asks(&blip), [6]);
        let second_call = [&[ZOOM; 10][..], &[NONE; 5], &[ZOOM; 10]].concat();
        assert_eq!(asks(&second_call), [6, 21]);
    }

    #[test]
    fn a_recorded_call_is_not_asked_about_later() {
        let start = Instant::now();
        let mut watch = Watch::default();
        let apps = [ZOOM[0].to_string()];
        watch.update(start, &apps);
        watch.answered();
        let later = start + Duration::from_secs(1);
        watch.update(later, &apps);
        assert!(watch.in_use() && !watch.due(later + HOLD));
    }

    #[test]
    fn finds_its_own_children() {
        let mut child = std::process::Command::new("/bin/sleep").arg("5").spawn().unwrap();
        assert!(ours(child.id() as i32) && ours(std::process::id() as i32));
        assert!(!ours(1));
        let _ = child.kill();
        let _ = child.wait();
    }
}
