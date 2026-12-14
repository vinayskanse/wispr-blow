//! The Mac's own calendar, which holds the Google and Outlook accounts added to macOS.
//! It names meetings and offers notes as one begins. It is only read, and only after the
//! person connects it; nothing leaves the Mac.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::AnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::Bool;
use objc2_event_kit::{
    EKAuthorizationStatus, EKEntityType, EKEvent, EKEventStatus, EKEventStore, EKParticipantStatus, EKParticipantType,
};
use objc2_foundation::{NSDate, NSError};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::settings::Settings;
use crate::{notetaker, prompt};

/// Notes are offered this long before an event starts...
const LEAD: i64 = 60;
/// ...or this long after, if the app or the Mac was not awake in time.
const LATE: i64 = 5 * 60;
/// A meeting started this long before a call is taken to be that call.
const EARLY: i64 = 5 * 60;
/// How often the calendar is read again.
const REFRESH: Duration = Duration::from_secs(30);

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Event {
    title: String,
    /// Seconds since 1970.
    start: i64,
    end: i64,
    /// Names of the other people invited.
    pub attendees: Vec<String>,
    /// Someone else is invited, named or not.
    others: bool,
    /// It has a link to a video or phone call.
    call: bool,
}

impl Event {
    /// Something to take notes of, unlike a reminder to oneself.
    fn is_meeting(&self) -> bool {
        self.call || self.others
    }

    fn key(&self) -> String {
        format!("{} {}", self.start, self.title)
    }
}

/// Puts events in order and drops the copies that two accounts make of one event.
fn tidy(events: &mut Vec<Event>) {
    events.sort_by(|a, b| (a.start, a.end, &a.title, !a.is_meeting()).cmp(&(b.start, b.end, &b.title, !b.is_meeting())));
    events.dedup_by(|a, b| (a.start, a.end, &a.title) == (b.start, b.end, &b.title));
}

/// The event a meeting started now belongs to: a meeting before a note to oneself,
/// then the one that starts closest to now.
fn current(events: &[Event], now: i64) -> Option<&Event> {
    events
        .iter()
        .filter(|e| now < e.end && now >= e.start - if e.is_meeting() { EARLY } else { 0 })
        .min_by_key(|e| (!e.is_meeting(), (now - e.start).abs()))
}

/// The meeting to offer notes for now, if it has not been offered.
fn due<'a>(events: &'a [Event], now: i64, offered: &[String]) -> Option<&'a Event> {
    events
        .iter()
        .filter(|e| e.is_meeting() && now >= e.start - LEAD && now < offer_ends(e) && !offered.contains(&e.key()))
        .min_by_key(|e| (now - e.start).abs())
}

fn offer_ends(event: &Event) -> i64 {
    event.end.min(event.start + LATE)
}

/// True if the text holds a link that joins a call.
fn has_call_link(text: &str) -> bool {
    // A host, and how the path of a call on it begins.
    const CALLS: &[(&str, &[&str])] = &[
        ("zoom.us", &["j/", "my/", "w/", "s/"]),
        ("zoom.com", &["j/", "my/", "w/"]),
        ("zoomgov.com", &["j/", "my/"]),
        ("meet.google.com", &[""]),
        ("teams.microsoft.com", &["l/meetup-join/", "meet/"]),
        ("teams.live.com", &["meet/"]),
        ("webex.com", &["meet/", "join/", "j.php", "wbxmjs/"]),
        ("facetime.apple.com", &["join"]),
        ("app.slack.com", &["huddle/"]),
        ("whereby.com", &[""]),
        ("meet.jit.si", &[""]),
        ("gotomeeting.com", &["join/"]),
        ("chime.aws", &[""]),
    ];
    // Links sit in plain text, in <brackets> or in the quotes of an HTML invitation.
    text.split(|c: char| c.is_whitespace() || "<>\"'()[],;".contains(c)).any(|word| {
        let word = word.split_once("://").map_or(word, |(_, rest)| rest);
        let Some((host, path)) = word.split_once('/') else { return false };
        let host = host.to_ascii_lowercase();
        CALLS.iter().any(|(domain, starts)| {
            let ours = host == *domain || host.strip_suffix(domain).is_some_and(|sub| sub.ends_with('.'));
            // Something must follow the host: a bare address is only a web page.
            ours && !path.is_empty() && starts.iter().any(|start| path.starts_with(start))
        })
    })
}

pub struct Calendar {
    /// Exists while the calendar is connected.
    file: PathBuf,
    on: AtomicBool,
    events: Mutex<Vec<Event>>,
    /// Events notes were offered or started for, so each is asked about once.
    offered: Mutex<Vec<String>>,
    /// Read again now, without waiting.
    stale: AtomicBool,
    /// Until then the calendar's card stands in for the one about the microphone.
    asked_until: AtomicI64,
}

impl Calendar {
    pub fn new(file: PathBuf) -> Self {
        Calendar {
            on: AtomicBool::new(file.exists()),
            file,
            events: Mutex::default(),
            offered: Mutex::default(),
            stale: AtomicBool::new(false),
            asked_until: AtomicI64::new(0),
        }
    }

    fn on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// "granted", "denied" or "ask" (macOS has not asked yet). Looking never shows a question.
fn access() -> &'static str {
    match unsafe { EKEventStore::authorizationStatusForEntityType(EKEntityType::Event) } {
        EKAuthorizationStatus::FullAccess => "granted",
        EKAuthorizationStatus::NotDetermined => "ask",
        _ => "denied",
    }
}

fn new_store() -> Retained<EKEventStore> {
    unsafe { EKEventStore::init(EKEventStore::alloc()) }
}

/// What the app needs of one event, or nothing for one that is not to be attended.
fn convert(event: &EKEvent) -> Option<Event> {
    if unsafe { event.isAllDay() || event.status() == EKEventStatus::Canceled } {
        return None;
    }
    let mut attendees: Vec<String> = Vec::new();
    let mut others = false;
    for person in unsafe { event.attendees() }.iter().flat_map(|list| list.iter()) {
        if unsafe { person.isCurrentUser() } {
            if unsafe { person.participantStatus() } == EKParticipantStatus::Declined {
                return None;
            }
            continue;
        }
        if matches!(unsafe { person.participantType() }, EKParticipantType::Room | EKParticipantType::Resource) {
            continue;
        }
        others = true;
        if let Some(name) = unsafe { person.name() }.map(|n| n.to_string())
            && !name.trim().is_empty()
            && !attendees.contains(&name)
        {
            attendees.push(name);
        }
    }
    let texts = [
        unsafe { event.URL() }.and_then(|url| url.absoluteString()),
        unsafe { event.location() },
        unsafe { event.notes() },
    ];
    Some(Event {
        title: unsafe { event.title() }.to_string().trim().to_string(),
        start: unsafe { event.startDate() }.timeIntervalSince1970() as i64,
        end: unsafe { event.endDate() }.timeIntervalSince1970() as i64,
        attendees,
        others,
        call: texts.iter().flatten().any(|text| has_call_link(&text.to_string())),
    })
}

/// The events running now or starting within a day.
fn read(store: &EKEventStore) -> Vec<Event> {
    let from = NSDate::dateWithTimeIntervalSinceNow(0.0);
    let to = NSDate::dateWithTimeIntervalSinceNow(24.0 * 3600.0);
    let found = unsafe {
        // Forgets what was read before, so that changes made since are seen.
        store.reset();
        let predicate = store.predicateForEventsWithStartDate_endDate_calendars(&from, &to, None);
        store.eventsMatchingPredicate(&predicate)
    };
    let mut events: Vec<Event> = found.iter().filter_map(|e| convert(&e)).collect();
    tidy(&mut events);
    events
}

fn card(event: &Event, now: i64) -> prompt::Prompt {
    let mut name: String = event.title.chars().take(60).collect();
    if name.len() < event.title.len() {
        name.push('…');
    }
    let name = if name.is_empty() { name } else { format!("{name}. ") };
    prompt::Prompt {
        kind: "calendar",
        title: if now < event.start { "Meeting about to start" } else { "Meeting has started" }.into(),
        text: format!("{name}Take notes with Wispr Blow?"),
        yes: "Take notes",
        no: "Not now",
        meeting: 0,
    }
}

/// Keeps the events up to date and offers notes, for as long as the app runs.
pub fn watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut store = None;
        let mut read_at: Option<Instant> = None;
        // When the card that is up stops being worth showing.
        let mut card_ends = 0;
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let calendar = app.state::<Calendar>();
            let stale = calendar.stale.swap(false, Ordering::Relaxed);
            let allowed = calendar.on() && access() == "granted";
            if !allowed {
                (store, read_at) = (None, None);
            }
            if !allowed || stale || read_at.is_none_or(|at| at.elapsed() >= REFRESH) {
                let events = autoreleasepool(|_| {
                    if allowed { read(store.get_or_insert_with(new_store)) } else { Vec::new() }
                });
                if allowed {
                    read_at = Some(Instant::now());
                }
                let mut kept = calendar.events.lock().unwrap();
                if *kept != events {
                    *kept = events;
                    drop(kept);
                    let _ = app.emit("calendar", ());
                }
            }

            let now = now();
            let state = notetaker::state(&app);
            if !allowed || state == "recording" || now >= card_ends {
                prompt::clear(&app, "calendar");
            }
            // The same switch as for the other offer of meeting notes.
            if state != "idle" || !app.state::<Settings>().meeting_notes.get() {
                continue;
            }
            let events = calendar.events.lock().unwrap().clone();
            let Some(event) = due(&events, now, &calendar.offered.lock().unwrap()).cloned() else { continue };
            // This says more than the card about the microphone, or one for an earlier event.
            prompt::clear(&app, "meeting");
            prompt::clear(&app, "calendar");
            if prompt::offer(&app, card(&event, now)) {
                calendar.offered.lock().unwrap().push(event.key());
                card_ends = offer_ends(&event);
                calendar.asked_until.store(card_ends, Ordering::Relaxed);
            }
        }
    });
}

/// True while the calendar has already asked about the meeting that is beginning.
pub fn asked(app: &AppHandle) -> bool {
    now() < app.state::<Calendar>().asked_until.load(Ordering::Relaxed)
}

/// The event for a meeting that is being started, which is then not offered again.
pub fn take_current(app: &AppHandle) -> Option<(String, Vec<String>)> {
    let calendar = app.state::<Calendar>();
    let event = current(&calendar.events.lock().unwrap(), now()).cloned()?;
    calendar.offered.lock().unwrap().push(event.key());
    Some((event.title, event.attendees))
}

#[derive(Serialize)]
pub struct View {
    /// "off", "ask", "denied" or "granted".
    state: &'static str,
    events: Vec<Event>,
}

#[tauri::command]
pub fn calendar_view(calendar: State<Calendar>) -> View {
    let state = if calendar.on() { access() } else { "off" };
    View { state, events: calendar.events.lock().unwrap().clone() }
}

/// The only place that may make macOS ask for the calendar.
#[tauri::command]
pub fn calendar_connect(app: AppHandle) -> Result<(), String> {
    let calendar = app.state::<Calendar>();
    std::fs::write(&calendar.file, "").map_err(|e| format!("Could not save: {e}"))?;
    calendar.on.store(true, Ordering::Relaxed);
    calendar.stale.store(true, Ordering::Relaxed);
    let _ = app.emit("calendar", ());
    if access() == "ask" {
        std::thread::spawn(move || {
            let (done, answered) = channel();
            let block = RcBlock::new(move |_: Bool, _: *mut NSError| {
                let _ = done.send(());
            });
            // Kept until the person has answered.
            let store = new_store();
            unsafe { store.requestFullAccessToEventsWithCompletion(RcBlock::as_ptr(&block)) };
            let _ = answered.recv();
            app.state::<Calendar>().stale.store(true, Ordering::Relaxed);
            let _ = app.emit("calendar", ());
        });
    }
    Ok(())
}

#[tauri::command]
pub fn calendar_disconnect(app: AppHandle) {
    let calendar = app.state::<Calendar>();
    let _ = std::fs::remove_file(&calendar.file);
    calendar.on.store(false, Ordering::Relaxed);
    calendar.events.lock().unwrap().clear();
    calendar.asked_until.store(0, Ordering::Relaxed);
    prompt::clear(&app, "calendar");
    let _ = app.emit("calendar", ());
}

#[tauri::command]
pub fn open_calendar_settings() {
    let _ = std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars")
        .status();
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEN: i64 = 36_000;

    fn event(title: &str, start: i64, minutes: i64, call: bool) -> Event {
        Event { title: title.into(), start, end: start + minutes * 60, call, ..Default::default() }
    }

    fn title(event: Option<&Event>) -> &str {
        event.map_or("", |e| &e.title)
    }

    #[test]
    fn a_meeting_takes_the_event_it_is_part_of() {
        let events = [event("Focus", TEN - 3600, 180, false), event("Standup", TEN, 15, true)];
        assert_eq!(title(current(&events, TEN - EARLY - 1)), "Focus");
        assert_eq!(title(current(&events, TEN - EARLY)), "Standup");
        assert_eq!(title(current(&events, TEN + 14 * 60)), "Standup");
        assert_eq!(title(current(&events, TEN + 15 * 60)), "Focus");
        assert_eq!(title(current(&events, TEN + 2 * 3600)), "");
        // A note to oneself counts only once it has begun.
        assert_eq!(title(current(&[event("Lunch", TEN, 60, false)], TEN - 1)), "");
    }

    #[test]
    fn the_next_of_two_back_to_back_meetings_wins_as_it_begins() {
        let events = [event("First", TEN - 3600, 60, true), event("Second", TEN, 60, true)];
        assert_eq!(title(current(&events, TEN - 1800 - 1)), "First");
        assert_eq!(title(current(&events, TEN - 60)), "Second");
    }

    #[test]
    fn offers_a_minute_before_and_only_once() {
        let events = [event("Review", TEN, 30, true)];
        assert_eq!(title(due(&events, TEN - LEAD - 1, &[])), "");
        assert_eq!(title(due(&events, TEN - LEAD, &[])), "Review");
        assert_eq!(title(due(&events, TEN + LATE - 1, &[])), "Review");
        assert_eq!(title(due(&events, TEN + LATE, &[])), "");
        assert_eq!(title(due(&events, TEN, &[events[0].key()])), "");
        // Over before it could be offered.
        assert_eq!(title(due(&[event("Short", TEN, 2, true)], TEN + 120, &[])), "");
    }

    #[test]
    fn offers_only_for_a_call_or_other_people() {
        let mut alone = event("Gym", TEN, 60, false);
        assert_eq!(due(std::slice::from_ref(&alone), TEN, &[]), None);
        alone.others = true;
        assert!(due(std::slice::from_ref(&alone), TEN, &[]).is_some());
    }

    #[test]
    fn one_event_in_two_accounts_is_shown_once() {
        let mut events = vec![event("Sync", TEN, 30, false), event("Early", TEN - 60, 30, false), event("Sync", TEN, 30, true)];
        tidy(&mut events);
        assert_eq!(events, [event("Early", TEN - 60, 30, false), event("Sync", TEN, 30, true)]);
    }

    #[test]
    fn knows_a_call_link_from_a_web_page() {
        for text in [
            "https://us02web.zoom.us/j/85012345678?pwd=abc",
            "Join: <https://teams.microsoft.com/l/meetup-join/19%3ameeting>",
            "<a href=\"https://meet.google.com/abc-defg-hij\">join</a>",
            "meet.google.com/abc-defg-hij",
            "Room 4, https://acme.webex.com/meet/asha.",
            "https://facetime.apple.com/join#v=1",
        ] {
            assert!(has_call_link(text), "{text}");
        }
        for text in [
            "",
            "Room 4",
            "https://zoom.us/pricing",
            "https://meet.google.com/",
            "https://notzoom.us/j/1",
            "https://example.com/zoom.us/j/1",
            "https://docs.google.com/document/d/1",
        ] {
            assert!(!has_call_link(text), "{text}");
        }
    }

    #[test]
    fn the_card_names_the_event_briefly() {
        let long = event(&"é".repeat(80), TEN, 30, true);
        assert_eq!(card(&long, TEN).text, format!("{}…. Take notes with Wispr Blow?", "é".repeat(60)));
        assert_eq!(card(&event("", TEN, 30, true), TEN - 1).text, "Take notes with Wispr Blow?");
    }
}
