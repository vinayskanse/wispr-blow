//! A card next to the flow bar, for warnings and choices while the app is not open.

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, WebviewUrl};
use tauri_nspanel::{CollectionBehavior, ManagerExt, PanelBuilder, PanelLevel, StyleMask, tauri_panel};

const LABEL: &str = "ask";
pub const WIDTH: f64 = 340.0;
pub const HEIGHT: f64 = 170.0;

tauri_panel! {
    panel!(AskPanel {
        config: {
            can_become_key_window: false,
            is_floating_panel: true
        }
    })
}

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Prompt {
    /// "mistake", "permission", "warning", "meeting" or "calendar".
    pub kind: &'static str,
    pub title: String,
    pub text: String,
    /// The two buttons.
    pub yes: &'static str,
    pub no: &'static str,
    /// The meeting a "mistake" card is about.
    pub meeting: u64,
}

#[derive(Default)]
pub struct Prompts {
    current: Mutex<Option<Prompt>>,
    /// Warnings already shown, so that one fault does not interrupt every dictation.
    warned: Mutex<Vec<String>>,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let panel = PanelBuilder::<_, AskPanel>::new(app, LABEL)
        .url(WebviewUrl::App("ask.html".into()))
        .title("Wispr Blow")
        .size(tauri::Size::Logical(LogicalSize { width: WIDTH, height: HEIGHT }))
        .level(PanelLevel::ScreenSaver)
        .has_shadow(false)
        .transparent(true)
        .no_activate(true)
        .hides_on_deactivate(false)
        .style_mask(StyleMask::empty().borderless().nonactivating_panel())
        .with_window(|w| w.decorations(false).transparent(true).focusable(false).accept_first_mouse(true))
        .collection_behavior(CollectionBehavior::new().can_join_all_spaces().full_screen_auxiliary())
        .build()?;
    panel.hide();
    Ok(())
}

pub fn show(app: &AppHandle, prompt: Prompt) {
    *app.state::<Prompts>().current.lock().unwrap() = Some(prompt);
    present(app);
}

/// Shows a card only if none is up, so it never pushes out a more important one.
pub fn offer(app: &AppHandle, prompt: Prompt) -> bool {
    {
        let prompts = app.state::<Prompts>();
        let mut current = prompts.current.lock().unwrap();
        if current.is_some() {
            return false;
        }
        *current = Some(prompt);
    }
    present(app);
    true
}

/// Moves a card that is up after the bar has moved.
pub fn reposition(app: &AppHandle) {
    if app.state::<Prompts>().current.lock().unwrap().is_some() {
        present(app);
    }
}

fn present(app: &AppHandle) {
    let _ = app.emit("prompt", ());
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window(LABEL)
            && let Some((x, y, below)) = crate::bar::beside(&handle, WIDTH, HEIGHT)
        {
            let _ = window.set_position(LogicalPosition::new(x, y));
            // Below the bar the card hugs the top of its window.
            let _ = handle.emit_to(LABEL, "card-below", below);
        }
        if let Ok(panel) = handle.get_webview_panel(LABEL) {
            panel.show();
        }
    });
}

/// A fault worth telling about, shown only if the app is not in front to show it itself.
pub fn warn(app: &AppHandle, text: &str) {
    if !in_front(app) && first_time(&app.state::<Prompts>(), text) {
        tell(app, text);
    }
}

/// The same, for the answer to something just clicked: shown every time.
pub fn tell(app: &AppHandle, text: &str) {
    if in_front(app) {
        return;
    }
    show(
        app,
        Prompt { kind: "warning", title: "Wispr Blow needs a look".into(), text: text.into(), yes: "Open Wispr Blow", no: "Dismiss", meeting: 0 },
    );
}

fn in_front(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .is_some_and(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false))
}

fn first_time(prompts: &Prompts, text: &str) -> bool {
    let mut warned = prompts.warned.lock().unwrap();
    if warned.iter().any(|w| w == text) {
        return false;
    }
    warned.push(text.into());
    true
}

/// Takes the card away, if it is about this meeting.
pub fn clear_meeting(app: &AppHandle, id: u64) {
    let about = app.state::<Prompts>().current.lock().unwrap().as_ref().is_some_and(|p| p.meeting == id);
    if about {
        close(app);
    }
}

/// Takes the card away, if it is of this kind.
pub fn clear(app: &AppHandle, kind: &str) {
    let showing = app.state::<Prompts>().current.lock().unwrap().as_ref().is_some_and(|p| p.kind == kind);
    if showing {
        close(app);
    }
}

fn close(app: &AppHandle) {
    app.state::<Prompts>().current.lock().unwrap().take();
    let _ = app.emit("prompt", ());
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Ok(panel) = handle.get_webview_panel(LABEL) {
            panel.hide();
        }
    });
}

#[tauri::command]
pub fn get_prompt(prompts: State<Prompts>) -> Option<Prompt> {
    prompts.current.lock().unwrap().clone()
}

/// `yes` is None when the card was closed without choosing.
#[tauri::command]
pub fn prompt_answer(app: AppHandle, yes: Option<bool>) {
    let Some(prompt) = app.state::<Prompts>().current.lock().unwrap().clone() else { return };
    close(&app);
    match (prompt.kind, yes) {
        // Closing keeps the meeting: nothing is thrown away unless asked.
        ("mistake", Some(true) | None) => crate::notetaker::meeting_keep(app, prompt.meeting),
        ("mistake", Some(false)) => crate::notetaker::meeting_delete(app, prompt.meeting),
        ("permission", Some(true)) => crate::system_audio::request_system_audio(),
        ("warning", Some(true)) => crate::show_window(&app),
        ("meeting" | "calendar", Some(true)) => crate::notetaker::start_from_card(&app),
        _ => {}
    }
}
