//! The switches shown both in the menu bar and in the window, and the speech model.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

use serde::Serialize;
use tauri::menu::CheckMenuItem;
use tauri::{AppHandle, Emitter, Manager, State, Wry};

use crate::catalog::{self, Kind};
use crate::downloads::{self, Downloads};
use crate::hotkey::Action;
use crate::{bar, engine};

/// A switch, and where a change from its default is remembered. Without a file
/// it goes back to the default at every start.
pub struct Switch {
    pub on: Arc<AtomicBool>,
    pub item: CheckMenuItem<Wry>,
    default: bool,
    changed_file: Option<PathBuf>,
}

impl Switch {
    pub fn new(
        app: &tauri::App,
        id: &str,
        label: &str,
        default: bool,
        changed_file: Option<PathBuf>,
    ) -> tauri::Result<Self> {
        let on = default != changed_file.as_ref().is_some_and(|f| f.exists());
        Ok(Switch {
            on: Arc::new(AtomicBool::new(on)),
            item: CheckMenuItem::with_id(app, id, label, true, on, None::<&str>)?,
            default,
            changed_file,
        })
    }

    pub fn get(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    fn set(&self, on: bool) {
        self.on.store(on, Ordering::Relaxed);
        let _ = self.item.set_checked(on);
        if let Some(file) = &self.changed_file {
            let _ = if on == self.default { std::fs::remove_file(file) } else { std::fs::write(file, "") };
        }
    }
}

pub struct Settings {
    pub fn_key: Switch,
    pub cleanup: Switch,
    pub bar: Switch,
    pub menu_text: Switch,
    pub tray: Switch,
    pub meeting_notes: Switch,
    pub sounds: Switch,
    /// Languages the person speaks, the main one first; empty if never chosen.
    pub languages: Arc<Mutex<Vec<String>>>,
    pub languages_file: PathBuf,
    /// Id of the speech model; the transcription thread watches it.
    pub model: Arc<Mutex<String>>,
    pub model_file: PathBuf,
    /// Id of the model that cleans up text; the cleanup thread watches it.
    pub text_model: Arc<Mutex<String>>,
    pub text_model_file: PathBuf,
    pub model_dir: PathBuf,
    /// To close the mic when the fn key is switched off mid-recording.
    pub keys: Sender<Action>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    fn_key: bool,
    cleanup: bool,
    bar: bool,
    menu_text: bool,
    tray: bool,
    meeting_notes: bool,
    sounds: bool,
    /// Names, for the line that opens the models screen.
    speech_model: String,
    text_model: String,
}

impl Settings {
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            fn_key: self.fn_key.get(),
            cleanup: self.cleanup.get(),
            bar: self.bar.get(),
            menu_text: self.menu_text.get(),
            tray: self.tray.get(),
            meeting_notes: self.meeting_notes.get(),
            sounds: self.sounds.get(),
            speech_model: engine::model(&self.model.lock().unwrap()).name.into(),
            text_model: catalog::text(&self.text_model.lock().unwrap()).name.into(),
        }
    }
}

/// Meeting notes tell the other people apart, so they need this model too.
pub fn fetch_speakers(app: &AppHandle) {
    let model = &catalog::SPEAKERS;
    if !app.state::<Settings>().model_dir.join(model.file).exists() {
        // The kind only matters for a model that is then chosen, which this is not.
        downloads::start(app, Kind::Speech, model, false);
    }
}

/// Used by both the menu and the window, so they always agree.
pub fn apply(app: &AppHandle, name: &str, on: bool) {
    let settings = app.state::<Settings>();
    match name {
        "fnKey" => {
            settings.fn_key.set(on);
            if !on {
                let _ = settings.keys.send(Action::HoldEnd);
            }
        }
        "cleanup" => settings.cleanup.set(on),
        "meetingNotes" => {
            settings.meeting_notes.set(on);
            if on {
                fetch_speakers(app);
            } else {
                app.state::<Downloads>().cancel(catalog::SPEAKERS.id);
            }
        }
        "sounds" => settings.sounds.set(on),
        "menuText" => {
            settings.menu_text.set(on);
            // Clears or shows the text straight away.
            crate::update(app, |_| {});
        }
        "tray" => {
            settings.tray.set(on);
            if let Some(tray) = app.tray_by_id("main") {
                let _ = tray.set_visible(on);
            }
        }
        "bar" => {
            settings.bar.set(on);
            bar::show(app, on);
        }
        _ => return,
    }
    let _ = app.emit("settings", settings.snapshot());
}

#[tauri::command]
pub fn get_settings(settings: State<Settings>) -> Snapshot {
    settings.snapshot()
}

#[tauri::command]
pub fn set_setting(app: AppHandle, name: String, on: bool) {
    apply(&app, &name, on);
}
