//! The "Models" screen inside Settings: what can be downloaded, what is
//! installed, and which speech and text model is in use.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::catalog::{self, Entry, Kind};
use crate::downloads::{self, Downloads, Progress};
use crate::settings::Settings;

pub fn dir(app: &AppHandle) -> PathBuf {
    app.state::<Settings>().model_dir.clone()
}

fn parse_kind(name: &str) -> Result<Kind, String> {
    match name {
        "speech" => Ok(Kind::Speech),
        "text" => Ok(Kind::Text),
        _ => Err(format!("Unknown kind of model: {name}")),
    }
}

fn find(kind: Kind, id: &str) -> Result<&'static Entry, String> {
    catalog::list(kind).iter().find(|m| m.id == id).ok_or_else(|| format!("Unknown model: {id}"))
}

/// This Mac's memory, in megabytes.
pub fn memory_mb() -> u64 {
    Command::new("/usr/sbin/sysctl")
        .args(["-n", "hw.memsize"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u64>().ok())
        .map_or(0, |bytes| bytes / (1 << 20))
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    id: &'static str,
    name: &'static str,
    help: &'static str,
    /// Size of the download.
    megabytes: u64,
    /// Average seconds to clean a spoken sentence in our own run. 0 if not run.
    secs: f32,
    languages: &'static [&'static str],
    /// Published error rate in percent per language (lower is better).
    errors: &'static [(&'static str, f32)],
    /// We have run it in this app ourselves.
    verified: bool,
    info_url: &'static str,
    license: &'static str,
    installed: bool,
    active: bool,
    progress: Option<Progress>,
    /// This Mac has enough memory.
    fits: bool,
    recommended: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct View {
    memory_mb: u64,
    /// Text cleanup also needs llama.cpp.
    server_found: bool,
    speech: Vec<Card>,
    text: Vec<Card>,
}

/// The model file is loaded into memory while it runs. It is only called a good
/// fit if that takes at most half of the Mac's memory, which leaves the rest for
/// macOS and the apps being used.
pub fn fits(entry: &Entry, memory_mb: u64) -> bool {
    memory_mb == 0 || entry.bytes * 2 <= memory_mb * (1 << 20)
}

fn cards(settings: &Settings, downloads: &Downloads, kind: Kind, memory: u64) -> Vec<Card> {
    let chosen = match kind {
        Kind::Speech => settings.model.lock().unwrap().clone(),
        Kind::Text => settings.text_model.lock().unwrap().clone(),
    };
    let list = catalog::list(kind);
    // Speech: the default. Text: the largest that fits this Mac and cleaned a
    // sentence in under a second in our test.
    let recommended = match kind {
        Kind::Speech => list[0].id,
        Kind::Text => list
            .iter()
            .filter(|m| fits(m, memory) && m.secs > 0.0 && m.secs < 1.0)
            .max_by_key(|m| m.bytes)
            .map_or(list[0].id, |m| m.id),
    };
    list.iter()
        .map(|m| Card {
            active: m.id == chosen,
            recommended: m.id == recommended,
            ..card(m, &settings.model_dir, downloads, memory)
        })
        .collect()
}

/// A model as shown, before it is known whether it is chosen or recommended.
fn card(m: &'static Entry, dir: &Path, downloads: &Downloads, memory: u64) -> Card {
    Card {
        id: m.id,
        name: m.name,
        help: m.help,
        megabytes: m.bytes / 1_000_000,
        secs: m.secs,
        languages: m.languages,
        errors: m.errors,
        verified: m.verified,
        info_url: m.info_url,
        license: m.license,
        installed: dir.join(m.file).exists(),
        active: false,
        progress: downloads.progress(m.id),
        fits: fits(m, memory),
        recommended: false,
    }
}

#[tauri::command]
pub fn get_models(settings: State<Settings>, downloads: State<Downloads>) -> View {
    let memory = memory_mb();
    View {
        memory_mb: memory,
        server_found: crate::cleanup::server_found(),
        speech: cards(&settings, &downloads, Kind::Speech, memory),
        text: cards(&settings, &downloads, Kind::Text, memory),
    }
}

/// Makes an installed model the one in use.
pub fn select(app: &AppHandle, kind: Kind, id: &str) {
    let settings = app.state::<Settings>();
    let (shared, file) = match kind {
        Kind::Speech => (&settings.model, &settings.model_file),
        Kind::Text => (&settings.text_model, &settings.text_model_file),
    };
    let _ = std::fs::write(file, id);
    *shared.lock().unwrap() = id.into();
    let _ = app.emit("models", ());
    let _ = app.emit("settings", settings.snapshot());
}

/// Uses a model, downloading it first if it is not installed yet.
#[tauri::command]
pub fn choose_model(app: AppHandle, kind: String, id: String) -> Result<(), String> {
    let kind = parse_kind(&kind)?;
    let entry = find(kind, &id)?;
    if dir(&app).join(entry.file).exists() {
        app.state::<Downloads>().chose(kind, entry.id);
        select(&app, kind, entry.id);
    } else {
        downloads::start(&app, kind, entry, true);
    }
    Ok(())
}

/// Downloads a model without switching to it.
#[tauri::command]
pub fn download_model(app: AppHandle, kind: String, id: String) -> Result<(), String> {
    let kind = parse_kind(&kind)?;
    downloads::start(&app, kind, find(kind, &id)?, false);
    Ok(())
}

/// One model the setup screen installs.
#[derive(Serialize)]
pub struct Item {
    what: &'static str,
    name: &'static str,
    megabytes: u64,
    installed: bool,
    progress: Option<Progress>,
}

/// The speech, cleanup and speaker models a new install needs for these choices.
fn needed(app: &AppHandle, codes: &[String], meetings: bool) -> Vec<(&'static str, Kind, &'static Entry)> {
    let settings = app.state::<Settings>();
    let mut list = vec![("Turns your voice into text", Kind::Speech, crate::languages::pick(codes, memory_mb()))];
    if settings.cleanup.get() && crate::cleanup::server_found() {
        let text = catalog::text(&settings.text_model.lock().unwrap());
        list.push(("Cleans up what you said", Kind::Text, text));
    }
    if meetings {
        // Its kind is never used: it is not chosen on the models screen.
        list.push(("Tells the people in a meeting apart", Kind::Speech, &catalog::SPEAKERS));
    }
    list
}

#[tauri::command]
pub fn setup_models(app: AppHandle, codes: Vec<String>, meetings: bool) -> Vec<Item> {
    let dir = dir(&app);
    let downloads = app.state::<Downloads>();
    needed(&app, &codes, meetings)
        .into_iter()
        .map(|(what, _, m)| Item {
            what,
            name: m.name,
            megabytes: m.bytes / 1_000_000,
            installed: dir.join(m.file).exists(),
            progress: downloads.progress(m.id),
        })
        .collect()
}

/// Saves the setup choices and downloads whatever is still missing. Safe to call again
/// after a download fails: it carries on from where it stopped.
#[tauri::command]
pub fn install_models(app: AppHandle, codes: Vec<String>, meetings: bool) -> Result<(), String> {
    crate::languages::set_languages(app.clone(), codes.clone())?;
    // Starts the speaker model's download too.
    crate::settings::apply(&app, "meetingNotes", meetings);
    for (_, kind, entry) in needed(&app, &codes, false) {
        if kind == Kind::Text && !dir(&app).join(entry.file).exists() {
            downloads::start(&app, kind, entry, false);
        }
    }
    Ok(())
}

#[tauri::command]
pub fn cancel_download(id: String, downloads: State<Downloads>) {
    downloads.cancel(&id);
}

/// Opens a model's page in the browser. Only the model hub is allowed.
#[tauri::command]
pub fn open_link(url: String) -> Result<(), String> {
    if !url.starts_with("https://huggingface.co/") {
        return Err("That link is not allowed.".into());
    }
    Command::new("/usr/bin/open").arg(url).status().map_err(|e| e.to_string())?;
    Ok(())
}

/// Deletes a model's file. The one in use cannot be deleted.
#[tauri::command]
pub fn remove_model(app: AppHandle, kind: String, id: String) -> Result<(), String> {
    let kind = parse_kind(&kind)?;
    let entry = find(kind, &id)?;
    let settings = app.state::<Settings>();
    let in_use = match kind {
        Kind::Speech => settings.model.lock().unwrap().clone(),
        Kind::Text => settings.text_model.lock().unwrap().clone(),
    };
    if in_use == entry.id {
        return Err("This model is in use. Choose another one first.".into());
    }
    let _ = std::fs::remove_file(settings.model_dir.join(entry.file));
    let _ = std::fs::remove_file(settings.model_dir.join(format!("{}.part", entry.file)));
    let _ = app.emit("models", ());
    Ok(())
}
