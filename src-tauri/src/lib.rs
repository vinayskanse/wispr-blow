mod audio;
mod bar;
mod calendar;
mod catalog;
mod cleanup;
mod dictation;
mod dictionary;
mod energy;
mod downloads;
mod engine;
mod models;
mod notes;
mod notetaker;
mod prompt;
mod snippets;
mod speakers;
mod system_audio;
mod history;
mod hotkey;
mod languages;
mod meeting;
#[cfg(test)]
mod measure;
mod paste;
mod settings;
mod stats;
mod style;
mod transforms;
mod updates;

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use hotkey::Action;
use serde::Serialize;
use dictation::{End, Heard, Job};
use settings::{Settings, Switch};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{ActivationPolicy, AppHandle, Emitter, Manager, RunEvent, WindowEvent};

/// Shorter than this is an accidental tap (16 kHz samples).
const MIN_SAMPLES: usize = 16_000 * 3 / 10;

#[derive(Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Status {
    state: String,
    last_text: String,
    /// What was heard, when cleanup changed it.
    raw_text: String,
    error: String,
    can_paste: bool,
    /// Started by clicking the bar, which then shows buttons.
    from_bar: bool,
    #[serde(skip)]
    seconds: f32,
    /// The app in front when recording started.
    #[serde(skip)]
    app: String,
}

type SharedStatus = Arc<Mutex<Status>>;

fn update(app: &AppHandle, change: impl FnOnce(&mut Status)) {
    let status = {
        let shared = app.state::<SharedStatus>();
        let mut status = shared.lock().unwrap();
        let before = status.error.clone();
        change(&mut status);
        status.can_paste = paste::can_paste();
        let fresh = !status.error.is_empty() && status.error != before;
        (status.clone(), fresh)
    };
    let (status, fresh) = status;
    if fresh {
        prompt::warn(app, &status.error);
    }
    if let Some(tray) = app.tray_by_id("main") {
        // The bar at the bottom already shows this, so the text is optional.
        let title = match status.state.as_str() {
            _ if !app.state::<Settings>().menu_text.get() => "",
            "recording" => "● REC",
            "working" => "…",
            _ => "",
        };
        let _ = tray.set_title(Some(title));
    }
    let _ = app.emit("status", status);
}

fn set_state(app: &AppHandle, state: &str) {
    update(app, |s| s.state = state.into());
}

fn fail(app: &AppHandle, error: String) {
    update(app, |s| {
        s.state = "ready".into();
        s.error = error;
    });
}

#[tauri::command]
fn get_status(status: tauri::State<SharedStatus>) -> Status {
    let mut status = status.lock().unwrap().clone();
    status.can_paste = paste::can_paste();
    status
}

#[tauri::command]
fn open_accessibility_settings() {
    paste::open_accessibility_settings();
}

#[tauri::command]
fn get_snippets(snippets: tauri::State<snippets::Snippets>) -> Vec<snippets::Snippet> {
    snippets.list()
}

#[tauri::command]
fn save_snippets(
    app: AppHandle,
    snippets: Vec<snippets::Snippet>,
    store: tauri::State<snippets::Snippets>,
) -> Result<(), String> {
    store.save(&snippets)?;
    let _ = app.emit("snippets", ());
    Ok(())
}

#[tauri::command]
fn get_notes(notes: tauri::State<notes::Notes>) -> Vec<notes::Note> {
    notes.list()
}

#[tauri::command]
fn save_note(app: AppHandle, id: u64, body: String, notes: tauri::State<notes::Notes>) -> Result<notes::Note, String> {
    let note = notes.save(id, body)?;
    let _ = app.emit("notes", ());
    Ok(note)
}

#[tauri::command]
fn rename_note(app: AppHandle, id: u64, title: String, notes: tauri::State<notes::Notes>) -> Result<(), String> {
    notes.rename(id, title)?;
    let _ = app.emit("notes", ());
    Ok(())
}

#[tauri::command]
fn delete_note(app: AppHandle, id: u64, notes: tauri::State<notes::Notes>) -> Result<(), String> {
    notes.delete(id)?;
    let _ = app.emit("notes", ());
    Ok(())
}

#[tauri::command]
fn get_history(history: tauri::State<history::History>) -> Vec<history::Entry> {
    history.list()
}

#[tauri::command]
fn delete_history(app: AppHandle, time: u64, history: tauri::State<history::History>) {
    history.delete(time);
    let _ = app.emit("history", ());
}

#[tauri::command]
fn clear_history(app: AppHandle, history: tauri::State<history::History>) {
    history.clear();
    let _ = app.emit("history", ());
}

/// Opens the licences of the software inside the app.
#[tauri::command]
fn open_licences(app: AppHandle) -> Result<(), String> {
    let file = app.path().resource_dir().map_err(|e| e.to_string())?.join("NOTICES.txt");
    std::process::Command::new("/usr/bin/open").arg("-t").arg(file).status().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn get_battery() -> Option<f64> {
    energy::battery_wh()
}

/// True if this run was only meant to print the system audio permission.
pub fn answer_permission_check() -> bool {
    let asked = std::env::args().any(|a| a == system_audio::CHECK_FLAG);
    if asked {
        println!("{}", system_audio::read());
    }
    asked
}

/// Where bug reports and ideas go.
const FEEDBACK_EMAIL: &str = "kanasevinay9451@gmail.com";

/// What a command prints, without the line break.
fn output(program: &str, arg: &[&str]) -> String {
    std::process::Command::new(program)
        .args(arg)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Opens a Gmail draft to the maker. The person reads it, changes what they like and
/// sends it themselves; nothing is sent from here.
fn draft(subject: &str, body: &str) {
    let encode = |text: &str| -> String {
        text.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    // A Gmail compose window in the default browser, since many people have no Mail app set up.
    let url = format!(
        "https://mail.google.com/mail/?view=cm&fs=1&to={FEEDBACK_EMAIL}&su={}&body={}",
        encode(subject),
        encode(&body)
    );
    let _ = std::process::Command::new("/usr/bin/open").arg(url).status();
}

fn macos() -> String {
    output("/usr/bin/sw_vers", &["-productVersion"])
}

#[tauri::command]
fn send_feedback(kind: String) {
    let (subject, ask) = match kind.as_str() {
        "bug" => ("Wispr Blow bug", "What happened?\n\n\nWhat did you expect instead?\n"),
        "praise" => (
            "Wispr Blow kind words",
            "What do you like about Wispr Blow?\n\n\nMay we quote this on the website? (yes / no)\nName to show, or anonymous:\n",
        ),
        _ => ("Wispr Blow feedback", "What would you change or improve?\n"),
    };
    draft(subject, &format!("{ask}\n---\nWispr Blow {}, macOS {}", env!("CARGO_PKG_VERSION"), macos()));
}

/// `numbers` is what the Insights page worked out: counts and model names, no dictated
/// text and no app names.
#[tauri::command]
fn share_insights(numbers: String) {
    let body = format!(
        "Here are my Wispr Blow numbers. (Delete any line you would rather not share.)\n\n{numbers}\n\n\
         Wispr Blow {}, macOS {}, {}, {} GB memory\n\n\
         Anything to add, such as a bug, an idea or what you like:\n\n\n\
         May these be shown on the website? (yes / no)\nName to show, or anonymous:\n",
        env!("CARGO_PKG_VERSION"),
        macos(),
        output("/usr/sbin/sysctl", &["-n", "machdep.cpu.brand_string"]),
        models::memory_mb() / 1024,
    );
    draft("My Wispr Blow insights", &body);
}

#[tauri::command]
fn get_footprint() -> energy::Footprint {
    energy::footprint()
}

#[tauri::command]
fn get_energy() -> Vec<energy::Entry> {
    energy::entries()
}

#[tauri::command]
fn get_stats(stats: tauri::State<stats::Stats>) -> Vec<stats::Record> {
    stats.list()
}

#[tauri::command]
fn clear_stats(app: AppHandle, stats: tauri::State<stats::Stats>) {
    stats.clear();
    energy::clear();
    let _ = app.emit("history", ());
}

#[tauri::command]
fn get_dictionary(dictionary: tauri::State<dictionary::Dictionary>) -> Vec<dictionary::Term> {
    dictionary.list()
}

#[tauri::command]
fn save_dictionary(
    app: AppHandle,
    terms: Vec<dictionary::Term>,
    dictionary: tauri::State<dictionary::Dictionary>,
) -> Result<(), String> {
    dictionary.save(&terms)?;
    let _ = app.emit("dictionary", ());
    Ok(())
}

/// Marks the first-run setup as finished.
struct SetUpFile(PathBuf);

#[tauri::command]
fn is_set_up(file: tauri::State<SetUpFile>) -> bool {
    file.0.exists()
}

#[tauri::command]
fn finish_setup(file: tauri::State<SetUpFile>) {
    let _ = std::fs::write(&file.0, "");
}

#[tauri::command]
fn open_microphone_settings() {
    if !tauri::async_runtime::block_on(tauri_plugin_macos_permissions::check_microphone_permission()) {
        open_settings("com.apple.preference.security?Privacy_Microphone");
    }
}

#[tauri::command]
fn open_keyboard_settings() {
    open_settings("com.apple.Keyboard-Settings.extension");
}

fn open_settings(pane: &str) {
    let _ = std::process::Command::new("/usr/bin/open")
        .arg(format!("x-apple.systempreferences:{pane}"))
        .status();
}

/// True when macOS does nothing of its own on an fn tap.
#[tauri::command]
fn fn_key_free() -> bool {
    std::process::Command::new("/usr/bin/defaults")
        .args(["read", "com.apple.HIToolbox", "AppleFnUsageType"])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "0")
}

/// A click on the bar: start, finish or cancel dictating.
#[tauri::command]
fn bar_action(action: String, settings: tauri::State<Settings>) {
    let action = match action.as_str() {
        "start" => Action::Click,
        "finish" => Action::Toggle,
        "cancel" => Action::Cancel,
        "notes" => Action::Notes,
        _ => return,
    };
    let _ = settings.keys.send(action);
}

/// Sends the loudness to the bar for as long as the recording lasts.
fn watch_level(app: AppHandle, level: audio::Level) {
    std::thread::spawn(move || {
        while let Some(now) = level.get() {
            let _ = app.emit_to("bar", "level", now);
            std::thread::sleep(Duration::from_millis(50));
        }
    });
}

/// A dictation as its pieces come in.
#[derive(Default)]
struct SoFar {
    /// Cleaned where cleanup worked.
    text: String,
    raw: String,
    error: Option<String>,
}

/// fn + a number: rewrite the selected text in place.
fn run_transform(app: &AppHandle, cleaner: Option<&cleanup::Cleaner>, n: usize) {
    let Some(transform) = app.state::<transforms::Transforms>().list().into_iter().nth(n) else {
        return notice(app, "No transform on that number");
    };
    let Some(selected) = paste::selection() else {
        return notice(app, "Select some text first");
    };
    set_state(app, "working");
    let result = transforms::run(cleaner, &transform.instruction, Some(&selected));
    type_result(app, result, &transform.name, 0.0);
}

/// Command mode: what was said is applied to the selection, or written where the cursor is.
fn run_command(app: &AppHandle, cleaner: Option<&cleanup::Cleaner>, instruction: &str, seconds: f32) {
    if instruction.is_empty() {
        return notice(app, "I didn't catch that");
    }
    let selected = paste::selection();
    let result = transforms::run(cleaner, instruction, selected.as_deref());
    type_result(app, result, instruction, seconds);
}

/// A short message on the flow bar.
fn notice(app: &AppHandle, message: &str) {
    let _ = app.emit_to("bar", "bar-notice", message);
    set_state(app, "ready");
}

fn type_result(app: &AppHandle, result: Result<String, &str>, asked: &str, seconds: f32) {
    let text = match result {
        Ok(text) => text,
        Err(reason) => return notice(app, reason),
    };
    let pasted = paste::paste(&text);
    app.state::<history::History>().add(&text, asked, seconds);
    let _ = app.emit("history", ());
    update(app, |s| {
        if s.state != "recording" {
            s.state = "ready".into();
        }
        s.last_text = text;
        s.raw_text = String::new();
        s.error = pasted.err().unwrap_or_default();
    });
}

/// A quiet sound, so starting and stopping can be heard without looking.
fn chime(app: &AppHandle, name: &str) {
    if !app.state::<Settings>().sounds.get() {
        return;
    }
    let file = format!("/System/Library/Sounds/{name}.aiff");
    if let Ok(mut child) = std::process::Command::new("/usr/bin/afplay").args(["-v", "0.3"]).arg(file).spawn() {
        std::thread::spawn(move || child.wait());
    }
}

/// Owns the microphone and turns key presses into transcription jobs.
fn start_recorder(app: AppHandle, jobs: Sender<Job>) -> Sender<Action> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut recording: Option<audio::Recording> = None;
        // Audio not yet handed on, and how much already was.
        let mut pending: Vec<f32> = Vec::new();
        let mut handed_on = 0;
        // The recording is a spoken instruction.
        let mut command = false;
        loop {
            let action = match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(action) => action,
                Err(RecvTimeoutError::Timeout) => {
                    // Still talking: send off what is finished, at a pause.
                    // An instruction is short and read as one.
                    if let Some(r) = recording.as_ref().filter(|_| !command) {
                        pending.extend(r.drain());
                        if let Some(at) = dictation::cut(&pending) {
                            let rest = pending.split_off(at);
                            handed_on += at;
                            let _ = jobs.send(Job::Piece { audio: std::mem::replace(&mut pending, rest), end: None });
                        }
                    }
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            };
            let start = match action {
                Action::Notes => {
                    notetaker::toggle(&app);
                    continue;
                }
                Action::Cancel => {
                    if let Some(r) = recording.take() {
                        drop(r.stop());
                        let _ = jobs.send(Job::Cancel);
                        set_state(&app, "ready");
                    }
                    continue;
                }
                Action::Transform(n) => {
                    if recording.is_none() {
                        let _ = jobs.send(Job::Transform(n.into()));
                    }
                    continue;
                }
                Action::CommandEnd if !command => continue,
                Action::CommandStart => true,
                Action::CommandEnd => false,
                Action::HoldStart => true,
                Action::HoldEnd => false,
                Action::Toggle => recording.is_none(),
                Action::Click => true,
            };
            match start {
                true if recording.is_none() => {
                    match audio::start() {
                        Ok(r) => {
                            watch_level(app.clone(), r.level());
                            recording = Some(r);
                            pending.clear();
                            handed_on = 0;
                            command = action == Action::CommandStart;
                            chime(&app, "Tink");
                            update(&app, |s| {
                                s.from_bar = action == Action::Click;
                                s.state = "recording".into();
                                s.error.clear();
                            });
                            // The mic is already open, so this costs no speech.
                            let front = stats::front_app();
                            energy::mark();
                            update(&app, |s| s.app = front);
                        }
                        Err(e) => fail(&app, e),
                    }
                }
                false => {
                    let Some(r) = recording.take() else { continue };
                    let stopped = std::time::Instant::now();
                    chime(&app, "Pop");
                    pending.extend(r.stop());
                    let samples = std::mem::take(&mut pending);
                    let whole = handed_on == 0;
                    if whole && samples.len() < MIN_SAMPLES {
                        set_state(&app, "ready");
                    } else if whole && samples.iter().all(|&s| s == 0.0) {
                        fail(&app, "The microphone sent only silence. Allow it in System Settings > Privacy & Security > Microphone.".into());
                    } else {
                        let seconds = (handed_on + samples.len()) as f32 / 16_000.0;
                        update(&app, |s| s.state = "working".into());
                        let _ = jobs.send(Job::Piece { audio: samples, end: Some(End { stopped, seconds, command }) });
                    }
                }
                true => {}
            }
        }
    });
    tx
}

/// The app lives in the menu bar; it has a Dock icon only while the window is open.
pub(crate) fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = app.set_activation_policy(ActivationPolicy::Regular);
        let _ = window.show();
        let _ = window.set_focus();
        update(app, |_| {});
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_macos_permissions::init())
        .plugin(tauri_nspanel::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(SharedStatus::default())
        .invoke_handler(tauri::generate_handler![
            get_status,
            open_accessibility_settings,
            get_history,
            delete_history,
            clear_history,
            get_stats,
            clear_stats,
            get_dictionary,
            save_dictionary,
            get_snippets,
            style::get_style,
            style::save_style,
            transforms::get_transforms,
            transforms::save_transforms,
            save_snippets,
            get_notes,
            save_note,
            delete_note,
            rename_note,
            is_set_up,
            finish_setup,
            settings::get_settings,
            settings::set_setting,
            models::get_models,
            models::setup_models,
            models::install_models,
            models::choose_model,
            languages::language_plan,
            languages::set_languages,
            models::download_model,
            models::cancel_download,
            models::remove_model,
            models::open_link,
            send_feedback,
            share_insights,
            get_energy,
            get_footprint,
            get_battery,
            open_licences,
            notetaker::open_panel,
            notetaker::open_in_app,
            notetaker::meeting_download,
            notetaker::meetings,
            notetaker::meeting_status,
            notetaker::meeting_start,
            notetaker::meeting_stop,
            notetaker::meeting_thoughts,
            notetaker::meeting_label,
            notetaker::meeting_keep,
            notetaker::meeting_name,
            prompt::get_prompt,
            prompt::prompt_answer,
            notetaker::folders,
            notetaker::folder_create,
            notetaker::folder_delete,
            notetaker::meeting_ask,
            notetaker::meeting_summarize,
            notetaker::meeting_delete,
            calendar::calendar_view,
            calendar::calendar_connect,
            calendar::calendar_disconnect,
            calendar::open_calendar_settings,
            system_audio::system_audio_state,
            system_audio::request_system_audio,
            system_audio::open_audio_capture_settings,
            bar_action,
            bar::bar_drag,
            bar::bar_moved,
            bar::get_bar_layout,
            bar::reset_bar,
            updates::get_update,
            updates::check_update,
            updates::install_update,
            updates::set_auto_update,
            open_microphone_settings,
            open_keyboard_settings,
            fn_key_free
        ])
        .setup(|app| {
            let handle = app.handle().clone();

            let data_dir = app.path().app_data_dir()?;
            // The app was called Voice Flow before: keep its models, history and settings.
            if let Some(parent) = data_dir.parent() {
                let old = parent.join("com.voiceflow.desktop");
                if old.exists() && !data_dir.exists() {
                    let _ = std::fs::rename(&old, &data_dir);
                }
            }
            std::fs::create_dir_all(&data_dir)?;
            let fn_key = Switch::new(app, "fnKey", "Fn key dictation", true, None)?;
            let cleanup = Switch::new(app, "cleanup", "Clean up text", true, Some(data_dir.join("cleanup-off")))?;
            let flow_bar = Switch::new(app, "bar", "Show flow bar", true, Some(data_dir.join("bar-off")))?;
            let menu_text = Switch::new(app, "menuText", "Status text in menu bar", false, Some(data_dir.join("menu-text-on")))?;
            let tray_icon = Switch::new(app, "tray", "Menu bar icon", false, Some(data_dir.join("tray-on")))?;
            let show_icon = tray_icon.get();
            let meeting_notes = Switch::new(app, "meetingNotes", "Meeting notes", true, Some(data_dir.join("meeting-detect-off")))?;
            let sounds = Switch::new(app, "sounds", "Sounds", true, Some(data_dir.join("sounds-off")))?;
            let open = MenuItem::with_id(app, "show", "Open Wispr Blow", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let line = PredefinedMenuItem::separator(app)?;
            let line_below = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&open, &line, &fn_key.item, &cleanup.item, &flow_bar.item, &meeting_notes.item, &sounds.item, &menu_text.item, &tray_icon.item, &line_below, &quit])?;

            let show_bar = flow_bar.get();
            let (jobs, job_queue) = channel();
            let keys = start_recorder(handle.clone(), jobs);
            let listening = fn_key.on.clone();
            let cleanup_on = cleanup.on.clone();
            let model_file = data_dir.join("model");
            let saved_model = std::fs::read_to_string(&model_file).unwrap_or_default();
            let chosen_model = Arc::new(Mutex::new(engine::model(saved_model.trim()).id.to_string()));
            let text_model_file = data_dir.join("text-model");
            let saved_text = std::fs::read_to_string(&text_model_file).unwrap_or_default();
            let chosen_text = Arc::new(Mutex::new(catalog::text(saved_text.trim()).id.to_string()));
            app.manage(downloads::Downloads::default());
            app.manage(prompt::Prompts::default());
            energy::start(data_dir.join("energy.json"));
            app.manage(notetaker::Notetaker::new(data_dir.join("meetings.json")));
            app.manage(calendar::Calendar::new(data_dir.join("calendar-on")));
            let languages_file = data_dir.join("languages");
            let spoken = Arc::new(Mutex::new(languages::load(&languages_file)));
            app.manage(Settings {
                languages: spoken.clone(),
                languages_file,
                fn_key,
                cleanup,
                bar: flow_bar,
                menu_text,
                tray: tray_icon,
                meeting_notes,
                sounds,
                model: chosen_model.clone(),
                model_file,
                text_model: chosen_text.clone(),
                text_model_file,
                model_dir: data_dir.join("models"),
                keys: keys.clone(),
            });
            let history = history::History::new(data_dir.join("history.jsonl"));
            let stats = stats::Stats(data_dir.join("stats.jsonl"));
            // The first time, count what is already in history.
            if stats.is_new() {
                for entry in history.list().iter().rev() {
                    let heard = if entry.raw.is_empty() { &entry.text } else { &entry.raw };
                    stats.add(&stats::Record {
                        time: entry.time,
                        words: stats::words(&entry.text),
                        seconds: entry.seconds,
                        fixed: stats::fixed_words(heard, &entry.text),
                        app: String::new(),
                        ..Default::default()
                    });
                }
            }
            app.manage(history);
            app.manage(stats);
            app.manage(dictionary::Dictionary(data_dir.join("dictionary.json")));
            app.manage(snippets::Snippets(data_dir.join("snippets.json")));
            app.manage(notes::Notes(data_dir.join("notes.json")));
            app.manage(style::Style(data_dir.join("style.json")));
            app.manage(transforms::Transforms(data_dir.join("transforms.json")));
            app.manage(SetUpFile(data_dir.join("set-up")));

            TrayIconBuilder::with_id("main")
                .icon_templated(tauri::include_image!("icons/tray.png"))
                // Takes the colour of the menu bar.
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_window(app),
                    "quit" => app.exit(0),
                    name => {
                        let settings = app.state::<Settings>();
                        let switch = match name {
                            "fnKey" => &settings.fn_key,
                            "cleanup" => &settings.cleanup,
                            "bar" => &settings.bar,
                            "menuText" => &settings.menu_text,
                            "tray" => &settings.tray,
                            "meetingNotes" => &settings.meeting_notes,
                            "sounds" => &settings.sounds,
                            _ => return,
                        };
                        // macOS has already flipped the tick; follow it.
                        let on = switch.item.is_checked().unwrap_or(!switch.get());
                        settings::apply(app, name, on);
                    }
                })
                .build(app)?;
            if let Some(tray) = app.tray_by_id("main") {
                let _ = tray.set_visible(show_icon);
            }

            // Start quietly in the menu bar, unless something needs the user.
            app.set_activation_policy(ActivationPolicy::Accessory);
            if !data_dir.join("set-up").exists() || !paste::can_paste() {
                show_window(&handle);
            }

            // After the policy above: switching it takes panels off the screen.
            bar::create(&handle, show_bar, data_dir.join("bar-place"))?;
            prompt::create(&handle)?;
            updates::start(&handle, &data_dir);
            meeting::watch(handle.clone());
            calendar::watch(handle.clone());

            let model_dir = data_dir.join("models");
            // A new install fetches nothing until the setup screen says what is wanted.
            let set_up = data_dir.join("set-up");
            let set_up_done = set_up.exists();

            // Fetch the cleanup model too, so a new install cleans text without a visit
            // to Settings. The speech model is fetched by its own worker below.
            let text = catalog::text(&chosen_text.lock().unwrap());
            if set_up.exists() && cleanup_on.load(Ordering::Relaxed) && cleanup::server_found() && !model_dir.join(text.file).exists() {
                downloads::start(&handle, catalog::Kind::Text, text, false);
            }

            if set_up_done && handle.state::<Settings>().meeting_notes.get() {
                settings::fetch_speakers(&handle);
            }

            // Cleanup runs on its own thread so the model can load without
            // delaying dictation, and is stopped to free memory when off.
            let (texts, text_queue) = channel::<Heard>();
            let cleaner_dir = model_dir.clone();
            let cleaner_app = handle.clone();
            std::thread::spawn(move || {
                let mut cleaner: Option<cleanup::Cleaner> = None;
                let mut loaded = "";
                let mut so_far = SoFar::default();
                loop {
                    let clean = cleanup_on.load(Ordering::Relaxed);
                    let wanted = catalog::text(&chosen_text.lock().unwrap());
                    let mut problem = String::new();
                    // A different model was chosen: stop the old one first.
                    if !clean || loaded != wanted.id {
                        cleaner = None;
                    }
                    if clean && cleaner.is_none() {
                        match cleanup::Cleaner::start(&cleaner_dir, wanted) {
                            Ok(c) => {
                                cleaner = Some(c);
                                loaded = wanted.id;
                                // Drop an earlier "not downloaded" warning.
                                update(&cleaner_app, |s| {
                                    if s.error == cleanup::NO_MODEL {
                                        s.error.clear();
                                    }
                                });
                            }
                            Err(e) => problem = e,
                        }
                    }
                    let heard = match text_queue.recv_timeout(Duration::from_millis(500)) {
                        Ok(heard) => heard,
                        Err(RecvTimeoutError::Timeout) => continue,
                        Err(RecvTimeoutError::Disconnected) => return,
                    };
                    let (piece, error, speech_model, end) = match heard {
                        Heard::Piece { text, error, speech_model, end } => (text, error, speech_model, end),
                        Heard::Cancel => {
                            so_far = SoFar::default();
                            continue;
                        }
                        Heard::Transform(n) => {
                            run_transform(&cleaner_app, cleaner.as_ref(), n);
                            continue;
                        }
                    };
                    if let Some(end) = end.filter(|e| e.command) {
                        match error {
                            Some(e) => fail(&cleaner_app, e),
                            None => run_command(&cleaner_app, cleaner.as_ref(), &piece, end.seconds),
                        }
                        continue;
                    }
                    so_far.error = error.or(so_far.error.take());
                    if !piece.is_empty() {
                        so_far.raw = dictation::join(&so_far.raw, &piece);
                        // If the new words take something back, the last sentence goes through again.
                        let (head, tail) = if dictation::corrects(&piece) {
                            dictation::split_tail(&so_far.text)
                        } else {
                            (so_far.text.as_str(), "")
                        };
                        let again = dictation::join(tail, &piece);
                        let cleaned = cleaner.as_ref().and_then(|c| c.clean(&again));
                        so_far.text = match cleaned {
                            Some(cleaned) => dictation::join(head, &cleaned),
                            None => dictation::join(&so_far.text, &piece),
                        };
                    }
                    let Some(end) = end else { continue };
                    let done = std::mem::take(&mut so_far);
                    if done.text.is_empty() {
                        match done.error {
                            Some(e) => fail(&cleaner_app, e),
                            None => {
                                let _ = cleaner_app.emit_to("bar", "bar-notice", "I didn't catch that");
                                set_state(&cleaner_app, "ready");
                            }
                        }
                        continue;
                    }
                    if let Some(e) = done.error {
                        problem = e;
                    }
                    let raw = done.raw;
                    let app_name = cleaner_app.state::<SharedStatus>().lock().unwrap().app.clone();
                    let tone = cleaner_app.state::<style::Style>().load().of(&app_name);
                    let text = style::apply(tone, &dictation::drop_repeats(&done.text));
                    // After cleanup, so the model cannot undo the user's spellings.
                    let text = cleaner_app.state::<dictionary::Dictionary>().apply(&text);
                    // Last, so what you saved is typed exactly as saved.
                    let text = cleaner_app.state::<snippets::Snippets>().apply(&text);
                    let pasted = paste::paste(&format!("{text} "));
                    // From letting go of the key to the paste, for the speed shown in Insights.
                    let wait_ms = end.stopped.elapsed().as_millis() as u32;
                    let changed = if text == raw { "" } else { raw.as_str() };
                    let seconds = end.seconds;
                    // A meeting being written down would be counted in with it.
                    let joules = if notetaker::busy(&cleaner_app) { 0.0 } else { energy::since_mark() as f32 };
                    cleaner_app.state::<stats::Stats>().add(&stats::Record {
                        joules,
                        time: history::now(),
                        words: stats::words(&text),
                        seconds,
                        fixed: stats::fixed_words(if changed.is_empty() { &text } else { changed }, &text),
                        app: app_name,
                        wait_ms,
                        speech: catalog::speech(speech_model).name.into(),
                        cleanup: cleaner.as_ref().map_or_else(String::new, |_| catalog::text(loaded).name.into()),
                    });
                    cleaner_app.state::<history::History>().add(&text, changed, seconds);
                    let _ = cleaner_app.emit("history", ());
                    update(&cleaner_app, |s| {
                        // Not if the next dictation has already begun.
                        if s.state != "recording" {
                            s.state = "ready".into();
                        }
                        s.seconds = seconds;
                        s.raw_text = if text == raw { String::new() } else { raw };
                        s.last_text = text;
                        s.error = pasted.err().unwrap_or(problem);
                    });
                }
            });
            let download_app = handle.clone();
            std::thread::spawn(move || {
                let missing_app = download_app.clone();
                let on_missing = move |model| {
                    if set_up.exists() {
                        downloads::start(&missing_app, catalog::Kind::Speech, model, false);
                    }
                };
                let on_load = move |outcome: Option<Result<(), String>>| match outcome {
                    None => set_state(&download_app, "preparing"),
                    Some(Ok(())) => set_state(&download_app, "ready"),
                    Some(Err(e)) => fail(&download_app, e),
                };
                engine::worker(model_dir, chosen_model, spoken, job_queue, on_load, on_missing, move |heard| {
                    let _ = texts.send(heard);
                });
            });

            languages::resume(&handle);
            let esc_app = handle.clone();
            hotkey::listen(keys, listening, move || esc_app.state::<SharedStatus>().lock().unwrap().state == "recording");
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps the app running in the menu bar.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
                // The notes panel is only a side window; the main window is not affected.
                if window.label() != "main" {
                    return;
                }
                let _ = window.app_handle().set_activation_policy(ActivationPolicy::Accessory);
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            // The bar is shown once the app has finished starting.
            if let RunEvent::Ready = event {
                bar::show(app, app.state::<Settings>().bar.get());
            }
            // Opening the app again (Finder, Spotlight) brings the window back.
            if let RunEvent::Exit = event {
                energy::flush();
            }
            if let RunEvent::Reopen { .. } = event {
                show_window(app);
            }
        });
}
