//! Meeting notes: records the microphone ("You") and what the Mac plays ("Others"),
//! writes a live transcript, and summarises it when the meeting ends.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::settings::Settings;
use crate::dictation;
use crate::speakers::{self, Speakers};
use crate::{audio, catalog, cleanup, engine, history};

const RATE: usize = 16_000;
/// Each side is written down at the first pause after this long...
const MIN_CHUNK: usize = 3 * RATE;
/// ...and at its quietest moment by this length, if there was no pause.
const MAX_CHUNK: usize = 6 * RATE;
/// Below this loudness a chunk is treated as silence, so no words are invented.
const SILENCE: f32 = 0.004;
/// A summary reads about this much of the transcript.
const SUMMARY_CHARS: usize = 28_000;
/// With fewer spoken words than this and nothing typed, a meeting was probably started
/// by mistake. The same number is in Notetaker.tsx.
const FEW_WORDS: usize = 20;

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Line {
    /// Seconds from the start of the meeting.
    pub at: u32,
    /// "You" for the person taking the notes, "Others" for everyone else.
    pub who: String,
    pub text: String,
    /// Which other person spoke, from 1; 0 for "You" and if not told apart.
    #[serde(default)]
    pub speaker: u8,
}

#[derive(Serialize, Deserialize, Clone, Default)]
// `default`: meetings saved by an older version lack the newer fields.
#[serde(rename_all = "camelCase", default)]
pub struct Meeting {
    pub id: u64,
    pub seconds: u32,
    /// What the person typed during the meeting.
    pub thoughts: String,
    pub lines: Vec<Line>,
    /// Names the person gave to speaker numbers.
    pub names: BTreeMap<u8, String>,
    pub summary: String,
    pub title: String,
    /// Meetings with the same folder name are shown together.
    pub folder: String,
    /// Names of the others invited, from the calendar.
    pub attendees: Vec<String>,
    /// Too little was captured, and the person has not yet said whether to keep it.
    pub undecided: bool,
}

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// idle, recording or summarizing.
    state: String,
    /// The meeting being recorded or summarised.
    id: u64,
    error: String,
}

pub struct Notetaker {
    file: PathBuf,
    meetings: Mutex<Vec<Meeting>>,
    /// Kept apart from the meetings, so that an empty folder stays.
    folders: Mutex<Vec<String>>,
    status: Mutex<Status>,
    stop: Arc<AtomicBool>,
}

impl Notetaker {
    pub fn new(file: PathBuf) -> Self {
        let meetings: Vec<Meeting> = std::fs::read_to_string(&file)
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        let mut folders: Vec<String> = std::fs::read_to_string(file.with_file_name("folders.json"))
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        for meeting in &meetings {
            add_folder(&mut folders, &meeting.folder);
        }
        Notetaker {
            file,
            folders: Mutex::new(folders),
            meetings: Mutex::new(meetings),
            status: Mutex::new(Status { state: "idle".into(), ..Default::default() }),
            stop: Arc::new(AtomicBool::new(false)),
        }
    }

    /// How long each step took, for finding what is slow. Never the words. Written
    /// only while a file named `log-meetings` sits beside the meetings.
    fn log(&self, step: serde_json::Value) {
        if self.file.with_file_name("log-meetings").exists() {
            let file = self.file.with_file_name("meeting-timings.jsonl");
            if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
                let _ = std::io::Write::write_all(&mut file, format!("{step}\n").as_bytes());
            }
        }
    }

    fn save_folders(&self, folders: &[String]) -> Result<(), String> {
        let json = serde_json::to_string_pretty(folders).map_err(|e| e.to_string())?;
        std::fs::write(self.file.with_file_name("folders.json"), json).map_err(|e| format!("Could not save the folder: {e}"))
    }

    fn change(&self, id: u64, edit: impl FnOnce(&mut Meeting)) {
        let mut meetings = self.meetings.lock().unwrap();
        if let Some(meeting) = meetings.iter_mut().find(|m| m.id == id) {
            edit(meeting);
        }
        if let Ok(json) = serde_json::to_string_pretty(&*meetings) {
            let _ = std::fs::write(&self.file, json);
        }
    }
}

fn set_status(app: &AppHandle, state: &str, id: u64, error: &str) {
    *app.state::<Notetaker>().status.lock().unwrap() = Status { state: state.into(), id, error: error.into() };
    let _ = app.emit("meeting-status", ());
}

/// Recording or writing a summary, so the app should not restart.
pub fn busy(app: &AppHandle) -> bool {
    app.state::<Notetaker>().status.lock().unwrap().state != "idle"
}

#[tauri::command]
pub fn meetings(notes: State<Notetaker>) -> Vec<Meeting> {
    let mut all = notes.meetings.lock().unwrap().clone();
    all.reverse();
    all
}

#[tauri::command]
pub fn meeting_status(notes: State<Notetaker>) -> Status {
    notes.status.lock().unwrap().clone()
}

#[tauri::command]
pub fn meeting_thoughts(notes: State<Notetaker>, id: u64, text: String) {
    notes.change(id, |m| m.thoughts = text);
}

/// Adds a folder unless there is one by that name already, whatever the capitals.
/// Returns the name as saved, or nothing for a blank name.
fn add_folder(folders: &mut Vec<String>, name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    if let Some(same) = folders.iter().find(|f| f.to_lowercase() == name.to_lowercase()) {
        return Some(same.clone());
    }
    folders.push(name.into());
    folders.sort_by_key(|f| f.to_lowercase());
    Some(name.into())
}

#[tauri::command]
pub fn folders(notes: State<Notetaker>) -> Vec<String> {
    notes.folders.lock().unwrap().clone()
}

#[tauri::command]
pub fn folder_create(app: AppHandle, name: String) -> Result<String, String> {
    let notes = app.state::<Notetaker>();
    let mut folders = notes.folders.lock().unwrap();
    let saved = add_folder(&mut folders, &name).ok_or("A folder needs a name.")?;
    notes.save_folders(&folders)?;
    let _ = app.emit("meetings", ());
    Ok(saved)
}

/// Removes the folder only; the notes in it stay.
#[tauri::command]
pub fn folder_delete(app: AppHandle, name: String) -> Result<(), String> {
    let notes = app.state::<Notetaker>();
    {
        let mut folders = notes.folders.lock().unwrap();
        folders.retain(|f| f != &name);
        notes.save_folders(&folders)?;
    }
    let mut meetings = notes.meetings.lock().unwrap();
    for meeting in meetings.iter_mut().filter(|m| m.folder == name) {
        meeting.folder.clear();
    }
    if let Ok(json) = serde_json::to_string_pretty(&*meetings) {
        let _ = std::fs::write(&notes.file, json);
    }
    let _ = app.emit("meetings", ());
    Ok(())
}

#[tauri::command]
pub fn meeting_label(app: AppHandle, id: u64, title: String, folder: String) {
    app.state::<Notetaker>().change(id, |m| {
        m.title = title;
        m.folder = folder;
    });
    let _ = app.emit("meetings", ());
}

/// Names a speaker throughout one meeting; a blank name goes back to the number.
#[tauri::command]
pub fn meeting_name(app: AppHandle, id: u64, speaker: u8, name: String) {
    app.state::<Notetaker>().change(id, |m| set_name(m, speaker, &name));
    let _ = app.emit("meetings", ());
}

fn set_name(meeting: &mut Meeting, speaker: u8, name: &str) {
    match name.trim() {
        "" => meeting.names.remove(&speaker),
        name => meeting.names.insert(speaker, name.into()),
    };
}

/// What a line is labelled. The same is in Notetaker.tsx.
fn label(meeting: &Meeting, line: &Line) -> String {
    match line.speaker {
        0 => line.who.clone(),
        n => meeting.names.get(&n).cloned().unwrap_or_else(|| format!("Speaker {n}")),
    }
}

#[tauri::command]
pub fn meeting_keep(app: AppHandle, id: u64) {
    crate::prompt::clear_meeting(&app, id);
    app.state::<Notetaker>().change(id, |m| m.undecided = false);
    let _ = app.emit("meetings", ());
}

#[tauri::command]
pub fn meeting_delete(app: AppHandle, id: u64) {
    crate::prompt::clear_meeting(&app, id);
    let notes = app.state::<Notetaker>();
    if notes.status.lock().unwrap().id == id && notes.status.lock().unwrap().state != "idle" {
        return;
    }
    let mut meetings = notes.meetings.lock().unwrap();
    meetings.retain(|m| m.id != id);
    if let Ok(json) = serde_json::to_string_pretty(&*meetings) {
        let _ = std::fs::write(&notes.file, json);
    }
    let _ = app.emit("meetings", ());
}

#[tauri::command]
pub fn meeting_start(app: AppHandle) -> Result<u64, String> {
    let notes = app.state::<Notetaker>();
    if notes.status.lock().unwrap().state != "idle" {
        return Err("A meeting is already being recorded.".into());
    }
    if !app.state::<Settings>().meeting_notes.get() {
        return Err("Meeting notes are off. Turn them on in Settings.".into());
    }
    // Without the permission the Mac's sound would be silent, so ask instead of recording nothing.
    if crate::system_audio::state() != "granted" {
        crate::system_audio::request_system_audio();
        return Err("permission: Wispr Blow needs permission to hear the sound on this Mac for meeting notes.".into());
    }
    let mic = audio::start().map_err(|e| format!("Microphone: {e}"))?;
    let system = audio::start_system().map_err(|e| format!("System audio: {e}"))?;
    let id = history::now();
    let (title, attendees) = crate::calendar::take_current(&app).unwrap_or_default();
    notes.meetings.lock().unwrap().push(Meeting { id, title, attendees, ..Default::default() });
    notes.change(id, |_| {});
    notes.stop.store(false, Ordering::Relaxed);
    set_status(&app, "recording", id, "");
    let _ = app.emit("meetings", ());
    let worker_app = app.clone();
    std::thread::spawn(move || {
        let error = record(&worker_app, id, mic, system).err().unwrap_or_default();
        // The meeting is over: close the side panel and show the summary in the app.
        if let Some(panel) = worker_app.get_webview_window("notes") {
            let _ = panel.hide();
        }
        // A meeting with next to nothing in it is not summarised until the person asks.
        let notes = worker_app.state::<Notetaker>();
        let little = notes.meetings.lock().unwrap().iter().any(|m| m.id == id && thin(m));
        if little {
            notes.change(id, |m| m.undecided = true);
        }
        if little {
            set_status(&worker_app, "idle", id, &error);
            let _ = worker_app.emit("meetings", ());
            let heard = worker_app.state::<Notetaker>().meetings.lock().unwrap().iter().any(|m| m.id == id && !m.lines.is_empty());
            let said = if heard { "Only a few words were captured." } else { "Nothing was heard." };
            crate::prompt::show(
                &worker_app,
                crate::prompt::Prompt {
                    kind: "mistake",
                    title: "Started by mistake?".into(),
                    text: format!("{said} Keep this meeting or discard it."),
                    yes: "Keep",
                    no: "Discard",
                    meeting: id,
                },
            );
            return;
        }
        crate::show_window(&worker_app);
        let _ = worker_app.emit_to("main", "goto-meeting", id);
        set_status(&worker_app, "summarizing", id, &error);
        let error = match summarize(&worker_app, id) {
            Ok(()) => error,
            Err(e) if error.is_empty() => e,
            Err(_) => error,
        };
        set_status(&worker_app, "idle", id, &error);
        let _ = worker_app.emit("meetings", ());
    });
    Ok(id)
}

/// Brings the main window forward on the Notetaker page, showing one meeting.
#[tauri::command]
pub fn open_in_app(app: AppHandle, id: u64) {
    crate::show_window(&app);
    let _ = app.emit_to("main", "goto-meeting", id);
}

/// Opens the side panel on the right of the screen. It is hidden from screen sharing.
#[tauri::command]
pub fn open_panel(app: AppHandle) {
    show_panel(&app);
}

fn show_panel(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("notes") {
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let (width, mut height) = (460.0, 760.0);
    let mut builder = tauri::WebviewWindowBuilder::new(app, "notes", tauri::WebviewUrl::App("notes.html".into()))
        .title("Notetaker")
        .inner_size(width, height)
        .min_inner_size(320.0, 400.0)
        .theme(Some(tauri::Theme::Dark))
        .always_on_top(true)
        // The first click works even while another app is in front.
        .accept_first_mouse(true)
        .visible_on_all_workspaces(true)
        // Keeps the panel out of screenshots, recordings and screen sharing.
        .content_protected(true);
    if let Ok(Some(monitor)) = app.primary_monitor() {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        let x = (area.position.x as f64 + area.size.width as f64) / scale - width - 12.0;
        let y = area.position.y as f64 / scale + 12.0;
        height = (area.size.height as f64 / scale - 24.0).min(height);
        builder = builder.inner_size(width, height).position(x, y);
    }
    if let Ok(window) = builder.build() {
        let _ = window.set_focus();
    }
}

/// idle, recording or summarizing.
pub fn state(app: &AppHandle) -> String {
    app.state::<Notetaker>().status.lock().unwrap().state.clone()
}

/// "Take notes" on the meeting card: like fn+M, but it never stops a running meeting.
pub fn start_from_card(app: &AppHandle) {
    if state(app) == "idle" {
        let _ = app.state::<Settings>().keys.send(crate::hotkey::Action::Notes);
    }
}

/// Fn+M and the bar button: opens the panel and starts a meeting, or stops the running one.
pub fn toggle(app: &AppHandle) {
    let state = app.state::<Notetaker>().status.lock().unwrap().state.clone();
    if state == "idle" && crate::system_audio::state() != "granted" {
        crate::prompt::show(
            app,
            crate::prompt::Prompt {
                kind: "permission",
                title: "Allow system audio".into(),
                text: "Meeting notes need to hear the sound on this Mac. Allow it, then press fn+M again.".into(),
                yes: "Allow",
                no: "Not now",
                meeting: 0,
            },
        );
        return;
    }
    show_panel(app);
    match state.as_str() {
        "idle" => {
            if let Err(e) = meeting_start(app.clone()) {
                // The panel shows why nothing started.
                set_status(app, "idle", 0, &e);
            }
        }
        "recording" => app.state::<Notetaker>().stop.store(true, Ordering::Relaxed),
        _ => {}
    }
}

/// Saves the meeting as a Markdown file in Downloads and shows it in Finder.
#[tauri::command]
pub fn meeting_download(id: u64, text: String) -> Result<String, String> {
    let home = std::env::var("HOME").map_err(|e| e.to_string())?;
    let path = PathBuf::from(home).join("Downloads").join(format!("Meeting {id}.md"));
    std::fs::write(&path, text).map_err(|e| format!("Could not save: {e}"))?;
    let _ = std::process::Command::new("/usr/bin/open").arg("-R").arg(&path).status();
    Ok(path.display().to_string())
}

#[tauri::command]
pub fn meeting_stop(notes: State<Notetaker>) {
    notes.stop.store(true, Ordering::Relaxed);
}

/// Writes the summary again, for a meeting whose first try failed.
#[tauri::command]
pub fn meeting_summarize(app: AppHandle, id: u64) -> Result<(), String> {
    if app.state::<Notetaker>().status.lock().unwrap().state != "idle" {
        return Err("Wait for the current meeting to finish.".into());
    }
    set_status(&app, "summarizing", id, "");
    std::thread::spawn(move || {
        let error = summarize(&app, id).err().unwrap_or_default();
        set_status(&app, "idle", id, &error);
        let _ = app.emit("meetings", ());
    });
    Ok(())
}

/// Which side of a meeting: the mic, or the sound from this Mac.
const MIC: usize = 0;

/// Who is who. Both sides can hold several people, so the voices of each are told
/// apart and numbered in the order they are first heard. The first voice on the mic
/// is taken to be the person taking the notes.
#[derive(Default)]
struct Voices {
    /// (side, voice on that side) of Speaker 1, Speaker 2 and so on.
    others: Vec<(usize, u8)>,
    mine: Option<u8>,
}

impl Voices {
    /// What to call `voice` of a side; 0 is a voice that was not recognised.
    fn label(&mut self, side: usize, voice: u8) -> (&'static str, u8) {
        if side == MIC && (voice == 0 || *self.mine.get_or_insert(voice) == voice) {
            return ("You", 0);
        }
        if voice == 0 {
            return ("Others", 0);
        }
        let place = self.others.iter().position(|v| *v == (side, voice)).unwrap_or_else(|| {
            self.others.push((side, voice));
            self.others.len() - 1
        });
        ("Others", place as u8 + 1)
    }
}

/// 20 ms of audio.
const FRAME: usize = RATE / 50;

/// The power of each stretch that is louder than silence.
fn voiced(audio: &[f32]) -> impl Iterator<Item = f32> {
    audio.chunks_exact(FRAME).map(rms).filter(|level| *level >= SILENCE).map(|level| level * level)
}

/// What speech models write when they are given noise instead of words.
fn made_up(text: &str) -> bool {
    let plain: String = text.chars().filter(|c| c.is_alphabetic() || *c == ' ').collect::<String>().to_lowercase();
    matches!(plain.trim(), "" | "you" | "thank you" | "thanks" | "thank you very much" | "thanks for watching" | "bye" | "bye bye")
}

/// One side of the call: audio waiting to be turned into words.
struct Source<'s> {
    who: &'static str,
    speakers: Option<Speakers<'s>>,
    recording: audio::Recording,
    pending: Vec<f32>,
    /// Samples already handed on, to time each chunk.
    done: usize,
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

fn record(app: &AppHandle, id: u64, mic: audio::Recording, system: audio::Recording) -> Result<(), String> {
    let notes = app.state::<Notetaker>();
    let settings = app.state::<Settings>();
    let entry = engine::model(&settings.model.lock().unwrap());
    let mut session = engine::load(&settings.model_dir.join(entry.file))?;
    let mut problem = String::new();
    // Without the speaker model the meeting is still written down, as "You" and "Others".
    let speaker_model = settings.model_dir.join(catalog::SPEAKERS.file);
    // One for each side, as each has its own voices.
    let mut diarizers = [(); 2].map(|_| {
        speaker_model.exists().then(|| speakers::load(&speaker_model).map_err(|e| problem = e).ok()).flatten()
    });
    let [mic_voices, system_voices] =
        diarizers.each_mut().map(|d| d.as_mut().and_then(|d| Speakers::new(d).map_err(|e| problem = e).ok()));
    let mut sources = [
        Source { who: "You", speakers: mic_voices, recording: mic, pending: vec![], done: 0 },
        Source { who: "Others", speakers: system_voices, recording: system, pending: vec![], done: 0 },
    ];
    let mut voices = Voices::default();
    // Time the speaker model has taken on each side since that side's last chunk.
    let mut labelling = [Duration::ZERO; 2];
    let mut stopped_at = None;
    let started = std::time::Instant::now();

    loop {
        let stopping = notes.stop.load(Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(if stopping { 0 } else { 500 }));
        if stopping {
            stopped_at = Some(std::time::Instant::now());
        }
        for (side, source) in sources.iter_mut().enumerate() {
            let fresh = source.recording.drain();
            if let Some(speakers) = &mut source.speakers {
                let clock = std::time::Instant::now();
                let mut heard = speakers.hear(&fresh);
                if stopping {
                    heard = heard.and_then(|()| speakers.finish());
                }
                if let Err(e) = heard {
                    problem = e;
                    source.speakers = None;
                }
                labelling[side] += clock.elapsed();
            }
            source.pending.extend(fresh);
            let end = if stopping {
                source.pending.len()
            } else if let Some(end) = dictation::cut_between(&source.pending, MIN_CHUNK, MAX_CHUNK) {
                end
            } else {
                continue;
            };
            let chunk: Vec<f32> = source.pending.drain(..end).collect();
            let from = source.done;
            source.done += chunk.len();
            let turns = match &source.speakers {
                Some(speakers) => speakers.turns(from, chunk.len()),
                None => vec![(0..chunk.len(), 0)],
            };
            let listening = source.speakers.is_some();
            let spoken = engine::usable(entry, &settings.languages);
            let pieces = turns.len();
            let clock = std::time::Instant::now();
            let mut lines = write(&mut session, &chunk, source.who, from, turns, &spoken).unwrap_or_else(|e| {
                problem = e;
                vec![]
            });
            notes.log(serde_json::json!({
                "meeting": id,
                "step": "chunk",
                "side": if side == MIC { "mic" } else { "system" },
                "at_s": from / RATE,
                "audio_s": chunk.len() as f32 / RATE as f32,
                "pieces": pieces,
                "voices_ms": std::mem::take(&mut labelling[side]).as_millis() as u64,
                "words_ms": clock.elapsed().as_millis() as u64,
                "lines": lines.len(),
                // From the end of the chunk's sound until its words were ready.
                "lag_s": started.elapsed().as_secs_f32() - source.done as f32 / RATE as f32,
            }));
            // With no voice found in it, a stock phrase was made out of noise.
            lines.retain(|line| !(listening && line.speaker == 0 && made_up(&line.text)));
            for line in &mut lines {
                let (who, speaker) = voices.label(side, line.speaker);
                (line.who, line.speaker) = (who.into(), speaker);
            }
            if !lines.is_empty() {
                notes.change(id, |m| {
                    m.lines.extend(lines);
                    m.lines.sort_by_key(|l| l.at);
                });
                let _ = app.emit("meetings", ());
            }
        }
        notes.change(id, |m| m.seconds = started.elapsed().as_secs() as u32);
        if stopping {
            break;
        }
    }
    if let Some(clock) = stopped_at {
        notes.log(serde_json::json!({ "meeting": id, "step": "stop", "ms": clock.elapsed().as_millis() as u64 }));
    }
    let _ = app.emit("meetings", ());
    if problem.is_empty() { Ok(()) } else { Err(problem) }
}

/// Turns a chunk of one side into lines, one for each turn in it. `from` is where
/// the chunk starts, in samples since the meeting began.
fn write(
    session: &mut transcribe_cpp::Session,
    chunk: &[f32],
    who: &str,
    from: usize,
    turns: Vec<(Range<usize>, u8)>,
    spoken: &[String],
) -> Result<Vec<Line>, String> {
    let mut lines = Vec::new();
    for (range, speaker) in turns {
        let at = ((from + range.start) / RATE) as u32;
        let audio = &chunk[range];
        // Very short or silent audio only makes the model invent words. A click or
        // two is not enough: there has to be a third of a second of sound.
        if audio.len() < RATE / 2 || voiced(audio).count() < RATE / 3 / FRAME {
            continue;
        }
        let text = engine::transcribe(session, audio, spoken)?;
        if !text.is_empty() {
            lines.push(Line { at, who: who.into(), text, speaker });
        }
    }
    Ok(lines)
}

const INSTRUCTIONS: &str = "You write notes for a meeting from its transcript. \
\"You\" is the person taking the notes. Everyone else, in the room, on a call or in a video, is \"Others\", or is \
told apart as \"Speaker 1\", \"Speaker 2\" or by name; these labels can be wrong at times. \
The transcript may contain recognition mistakes. Use only what was said or written; never invent names, \
dates or decisions. Write Markdown with these sections, and leave out any section that has nothing in it:\n\
## Summary\nTwo to four sentences.\n\
## Key points\nShort bullets.\n\
## Decisions\nShort bullets.\n\
## Next steps\nShort bullets, with who does it when that was said.";

/// One side speaking is enough; this is only about how much there is at all.
fn thin(meeting: &Meeting) -> bool {
    let words: usize = meeting.lines.iter().map(|l| l.text.split_whitespace().count()).sum();
    words < FEW_WORDS && meeting.thoughts.trim().is_empty()
}

/// What the model reads about a meeting: the transcript and the typed notes.
fn material(meeting: &Meeting) -> String {
    let mut transcript = String::new();
    for line in &meeting.lines {
        transcript.push_str(&format!("{}: {}\n", label(meeting, line), line.text));
    }
    if transcript.chars().count() > SUMMARY_CHARS {
        // Keep the start and the end, where goals and decisions usually are.
        let head: String = transcript.chars().take(SUMMARY_CHARS / 2).collect();
        let tail: String = transcript.chars().rev().take(SUMMARY_CHARS / 2).collect::<Vec<_>>().into_iter().rev().collect();
        transcript = format!("{head}\n[…middle left out…]\n{tail}");
    }
    let mut text = format!("Transcript:\n{transcript}");
    if !meeting.attendees.is_empty() {
        let names = meeting.attendees.join(", ");
        text.push_str(&format!("\nInvited, according to the calendar (they may not all have spoken): {names}\n"));
    }
    if !meeting.thoughts.trim().is_empty() {
        text.push_str(&format!("\nThe note taker's own notes:\n{}\n", meeting.thoughts.trim()));
    }
    text
}

const ASK: &str = "You answer the note taker's question about a meeting, using only the transcript and notes given. \
\"You\" is the person asking; \"Others\", \"Speaker 1\" and other names are everyone else. Answer briefly in plain text. \
If the answer is not there, say so. If asked what they missed, tell them the latest points.";

/// Answers a question about one meeting, also while it is still running.
#[tauri::command]
pub async fn meeting_ask(app: AppHandle, id: u64, question: String) -> Result<String, String> {
    // Off the main thread: loading the model and answering take seconds.
    tauri::async_runtime::spawn_blocking(move || {
        let notes = app.state::<Notetaker>();
        let meeting = notes.meetings.lock().unwrap().iter().find(|m| m.id == id).cloned().ok_or("Meeting not found")?;
        if meeting.lines.is_empty() && meeting.thoughts.trim().is_empty() {
            return Err("Nothing has been heard yet.".into());
        }
        let settings = app.state::<Settings>();
        let entry = catalog::text(&settings.text_model.lock().unwrap());
        // Loaded for each question and freed after it, so a meeting does not hold the memory.
        let model = cleanup::Cleaner::start_with(&settings.model_dir, entry, 12_288)?;
        let prompt = format!("{}\nQuestion: {question}", material(&meeting));
        model.ask(ASK, &prompt, 600).ok_or_else(|| "The model did not answer. Try again.".to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn summarize(app: &AppHandle, id: u64) -> Result<(), String> {
    let notes = app.state::<Notetaker>();
    let meeting = notes.meetings.lock().unwrap().iter().find(|m| m.id == id).cloned().ok_or("Meeting not found")?;
    if meeting.lines.is_empty() && meeting.thoughts.trim().is_empty() {
        return Err("Nothing was heard, so there is nothing to summarise.".into());
    }
    let prompt = material(&meeting);

    let settings = app.state::<Settings>();
    let entry = catalog::text(&settings.text_model.lock().unwrap());
    let clock = std::time::Instant::now();
    let cleaner = cleanup::Cleaner::start_with(&settings.model_dir, entry, 12_288)?;
    let load_ms = clock.elapsed().as_millis() as u64;
    let summary = cleaner
        .ask(INSTRUCTIONS, &prompt, 1200)
        .ok_or("The summary model did not answer. Press Summarise to try again.")?;
    notes.log(serde_json::json!({
        "meeting": id,
        "step": "summary",
        "load_ms": load_ms,
        "write_ms": clock.elapsed().as_millis() as u64 - load_ms,
        "chars_in": prompt.len(),
    }));
    notes.change(id, |m| m.summary = summary);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn little_means_few_words_and_nothing_typed() {
        let line = |text: &str| Line { who: "You".into(), text: text.into(), ..Default::default() };
        let mut meeting = Meeting { lines: vec![line("stop the recording")], ..Default::default() };
        assert!(thin(&meeting));
        meeting.thoughts = "call Vinay".into();
        assert!(!thin(&meeting));
        meeting.thoughts.clear();
        meeting.lines.push(line(&"word ".repeat(FEW_WORDS)));
        assert!(!thin(&meeting));
    }

    #[test]
    fn voices_on_both_sides_are_numbered_and_the_first_on_the_mic_is_you() {
        let mut voices = Voices::default();
        assert_eq!(voices.label(MIC, 2), ("You", 0));
        assert_eq!(voices.label(1, 1), ("Others", 1));
        assert_eq!(voices.label(MIC, 1), ("Others", 2));
        assert_eq!(voices.label(1, 1), ("Others", 1));
        assert_eq!(voices.label(MIC, 2), ("You", 0));
    }

    #[test]
    fn noise_is_not_words() {
        assert!(made_up("Thank you.") && made_up(" Bye bye. ") && !made_up("Thank you, send it today."));
        let mut click = vec![0.0; RATE];
        click[..FRAME].fill(0.5);
        assert_eq!(voiced(&click).count(), 1);
    }

    #[test]
    fn folders_are_kept_once_and_sorted() {
        let mut folders = Vec::new();
        assert_eq!(add_folder(&mut folders, " Office "), Some("Office".into()));
        assert_eq!(add_folder(&mut folders, "office"), Some("Office".into()));
        assert_eq!(add_folder(&mut folders, "  "), None);
        add_folder(&mut folders, "meetings");
        assert_eq!(folders, ["meetings", "Office"]);
    }

    #[test]
    fn reads_meetings_saved_before_titles_and_folders() {
        let old = r#"[{"id":1,"seconds":2,"thoughts":"a","lines":[],"summary":"b"}]"#;
        let meetings: Vec<Meeting> = serde_json::from_str(old).unwrap();
        assert_eq!((meetings[0].summary.as_str(), meetings[0].title.as_str()), ("b", ""));
    }

    #[test]
    fn reads_lines_saved_before_speakers() {
        let old = r#"[{"id":1,"lines":[{"at":3,"who":"Others","text":"hi"}]}]"#;
        let meetings: Vec<Meeting> = serde_json::from_str(old).unwrap();
        assert_eq!(label(&meetings[0], &meetings[0].lines[0]), "Others");
        assert!(meetings[0].names.is_empty());
    }

    #[test]
    fn a_name_replaces_the_number_everywhere_and_survives_saving() {
        let line = Line { who: "Others".into(), text: "hi".into(), speaker: 2, ..Default::default() };
        let mut meeting = Meeting { lines: vec![line], ..Default::default() };
        assert!(material(&meeting).contains("Speaker 2: hi"));
        set_name(&mut meeting, 2, " Priti ");
        let saved: Meeting = serde_json::from_str(&serde_json::to_string(&meeting).unwrap()).unwrap();
        assert!(material(&saved).contains("Priti: hi"));
        set_name(&mut meeting, 2, "  ");
        assert!(material(&meeting).contains("Speaker 2: hi"));
    }

    /// Two or more `say` voices taking turns, through the meeting's own chunking with
    /// the real speaker model, which is downloaded to VF_DIR if it is not there.
    /// VF_ASR=<speech model .gguf> also writes the words; VF_VOICES picks the voices;
    /// VF_ROUNDS=15 says it all over again for a longer meeting.
    /// VF_DIR=/tmp/m cargo test --release separates_two_voices -- --ignored --nocapture
    #[test]
    #[ignore]
    fn separates_two_voices() {
        const SAID: [&str; 8] = [
            "Good morning everyone. Let us start with the release plan for next week, because a few things are still open.",
            "The build is ready, but the installer still fails on older machines, and I would like two more days to fix it.",
            "Two days is fine. Can you also write down the steps, so that support knows what to tell people?",
            "Yes, I will write them this afternoon and share them with the support team before the end of the day.",
            "I looked at the numbers from last month, and sign ups are up by almost twenty percent.",
            "That is very good news. Do we know where the new people are coming from?",
            "Mostly from the video we published. The search traffic is about the same as before.",
            "Then we should make another video, maybe one that shows the meeting notes.",
        ];
        let dir = PathBuf::from(std::env::var("VF_DIR").unwrap());
        let entry = &catalog::SPEAKERS;
        if !dir.join(entry.file).exists() {
            crate::downloads::fetch(entry, &dir, &AtomicBool::new(false), |_| {}).unwrap();
        }
        let voices = std::env::var("VF_VOICES").unwrap_or("Samantha,Daniel".into());
        let voices: Vec<&str> = voices.split(',').collect();

        // The sound of the call, and who is really speaking when.
        let (mut audio, mut said) = (Vec::new(), Vec::new());
        let wav = std::env::temp_dir().join(format!("vf-speakers-{}.wav", std::process::id()));
        let rounds = std::env::var("VF_ROUNDS").map_or(1, |n| n.parse().unwrap());
        for (i, words) in SAID.iter().cycle().take(SAID.len() * rounds).enumerate() {
            let voice = i % voices.len();
            let status = std::process::Command::new("/usr/bin/say")
                .args(["-v", voices[voice], "--data-format=LEF32@16000", "-o"])
                .arg(&wav)
                .arg(words)
                .status()
                .unwrap();
            assert!(status.success());
            let start = audio.len();
            audio.extend(hound::WavReader::open(&wav).unwrap().samples::<f32>().map(|s| s.unwrap()));
            said.push((start..audio.len(), voice));
            audio.extend([0.0; RATE * 7 / 10]);
        }
        let _ = std::fs::remove_file(&wav);

        let me = std::process::id();
        let mut session = std::env::var("VF_ASR").ok().map(|path| engine::load(path.as_ref()).unwrap());
        let before = crate::measure::tree_mb(me);
        let mut diarizer = speakers::load(&dir.join(entry.file)).unwrap();
        let mut others = Speakers::new(&mut diarizer).unwrap();
        let (mut pending, mut done, mut work, mut peak) = (Vec::new(), 0, Duration::ZERO, 0);
        let mut labelled: Vec<(Range<usize>, u8)> = Vec::new();
        let mut pieces = audio.chunks(RATE).peekable();
        while let Some(fresh) = pieces.next() {
            let last = pieces.peek().is_none();
            let clock = std::time::Instant::now();
            others.hear(fresh).unwrap();
            if last {
                others.finish().unwrap();
            }
            work += clock.elapsed();
            pending.extend_from_slice(fresh);
            let end = if last {
                pending.len()
            } else if let Some(end) = dictation::cut_between(&pending, MIN_CHUNK, MAX_CHUNK) {
                end
            } else {
                continue;
            };
            peak = peak.max(crate::measure::tree_mb(me));
            let chunk: Vec<f32> = pending.drain(..end).collect();
            let turns = others.turns(done, chunk.len());
            labelled.extend(turns.iter().map(|(r, s)| (done + r.start..done + r.end, *s)));
            if let Some(session) = &mut session {
                for line in write(session, &chunk, "Others", done, turns, &["en".into()]).unwrap() {
                    println!("{:>3}s Speaker {}: {}", line.at, line.speaker, line.text);
                }
            }
            done += chunk.len();
        }

        // The number each real utterance was mostly given.
        let mut numbers: Vec<Vec<u8>> = vec![Vec::new(); voices.len()];
        let (mut right, mut total) = (0, 0);
        for (truth, voice) in &said {
            let covered = |speaker: u8| -> usize {
                labelled.iter().filter(|l| l.1 == speaker).map(|l| l.0.end.min(truth.end).saturating_sub(l.0.start.max(truth.start))).sum()
            };
            let number = (0..=4).max_by_key(|&s| covered(s)).unwrap();
            println!("{}: {:.1}s-{:.1}s Speaker {number}", voices[*voice], truth.start as f32 / RATE as f32, truth.end as f32 / RATE as f32);
            numbers[*voice].push(number);
            right += covered(number);
            total += truth.len();
        }
        println!(
            "RESULT audio {:.1}s | speaker work {:.2}s | memory MB {} | time on the right label {:.1}%",
            audio.len() as f32 / RATE as f32,
            work.as_secs_f32(),
            peak.saturating_sub(before),
            right as f32 * 100.0 / total as f32,
        );
        let mut seen = std::collections::BTreeSet::new();
        for (voice, given) in voices.iter().zip(&numbers) {
            assert!(given[0] != 0 && given.iter().all(|&n| n == given[0]), "{voice} changed number: {given:?}");
            assert!(seen.insert(given[0]), "{voice} shares a number with someone else");
        }
    }
}
