//! New versions. The updater only takes an archive signed with the key whose
//! public half is in tauri.conf.json, and nothing is installed without a click.
//! The signed update files are made by scripts/release.sh.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::prompt::{self, Prompt};

/// Marks the address in tauri.conf.json as not filled in yet.
const PLACEHOLDER: &str = "REPLACE-ME";
const DAY: u64 = 24 * 60 * 60;

pub struct Updates {
    /// False while the address is a placeholder; then nothing goes on the network.
    set_up: bool,
    auto: AtomicBool,
    /// There when the daily check is switched off.
    off_file: PathBuf,
    /// When the last check was, in seconds since 1970.
    checked_file: PathBuf,
    now: Mutex<Progress>,
}

#[derive(Default)]
struct Progress {
    found: Option<Update>,
    /// "", "checking" or "installing".
    phase: &'static str,
    message: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    version: String,
    set_up: bool,
    auto: bool,
    available: Option<String>,
    phase: &'static str,
    message: String,
}

fn is_set_up(address: Option<&str>) -> bool {
    address.is_some_and(|a| !a.is_empty() && !a.contains(PLACEHOLDER))
}

/// At most once a day. A time in the future means the clock was changed.
fn due(last: Option<u64>, now: u64) -> bool {
    last.is_none_or(|last| now < last || now - last >= DAY)
}

fn seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs())
}

pub fn start(app: &AppHandle, data_dir: &Path) {
    let address = app.config().plugins.0.get("updater").and_then(|u| u["endpoints"][0].as_str());
    let set_up = is_set_up(address);
    let off_file = data_dir.join("update-check-off");
    app.manage(Updates {
        set_up,
        auto: AtomicBool::new(!off_file.exists()),
        off_file,
        checked_file: data_dir.join("update-checked"),
        now: Mutex::default(),
    });
    if !set_up {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        // Let the app finish starting first.
        std::thread::sleep(Duration::from_secs(30));
        loop {
            let updates = app.state::<Updates>();
            let last = std::fs::read_to_string(&updates.checked_file).ok().and_then(|t| t.trim().parse().ok());
            if updates.auto.load(Ordering::Relaxed) && due(last, seconds()) {
                check(&app, true);
            }
            std::thread::sleep(Duration::from_secs(60 * 60));
        }
    });
}

/// Takes the one job there can be at a time.
fn begin(app: &AppHandle, phase: &'static str) -> bool {
    let updates = app.state::<Updates>();
    {
        let mut now = updates.now.lock().unwrap();
        if !updates.set_up || !now.phase.is_empty() {
            return false;
        }
        now.phase = phase;
        now.message.clear();
    }
    let _ = app.emit("update", ());
    true
}

fn end(app: &AppHandle, change: impl FnOnce(&mut Progress)) {
    {
        let updates = app.state::<Updates>();
        let mut now = updates.now.lock().unwrap();
        now.phase = "";
        change(&mut now);
    }
    let _ = app.emit("update", ());
}

/// `by_itself` is the daily check: quiet unless there is something new, which
/// it then asks about on the card.
fn check(app: &AppHandle, by_itself: bool) {
    if !begin(app, "checking") {
        return;
    }
    let _ = std::fs::write(&app.state::<Updates>().checked_file, seconds().to_string());
    let result = tauri::async_runtime::block_on(async {
        app.updater_builder().timeout(Duration::from_secs(30)).build()?.check().await
    });
    match result {
        Ok(Some(mut update)) => {
            // The same limit would cut a slow download short.
            update.timeout = Some(Duration::from_secs(30 * 60));
            let version = update.version.clone();
            end(app, |now| now.found = Some(update));
            if by_itself {
                prompt::offer(
                    app,
                    Prompt {
                        kind: "update",
                        title: format!("Wispr Blow {version} is out"),
                        text: "Updating takes a moment and restarts Wispr Blow.".into(),
                        yes: "Update now",
                        no: "Later",
                        meeting: 0,
                    },
                );
            }
        }
        Ok(None) => {
            prompt::clear(app, "update");
            end(app, |now| {
                now.found = None;
                if !by_itself {
                    now.message = "You have the newest version.".into();
                }
            });
        }
        Err(e) => {
            eprintln!("update check: {e}");
            end(app, |now| {
                if !by_itself {
                    now.message = "Couldn't check. Try again later.".into();
                }
            });
        }
    }
}

/// Why a restart now would lose something.
fn busy(app: &AppHandle) -> Option<&'static str> {
    let state = app.state::<crate::SharedStatus>().lock().unwrap().state.clone();
    if state == "recording" || state == "working" {
        Some("Finish dictating first, then update.")
    } else if crate::notetaker::busy(app) {
        Some("Finish the meeting notes first, then update.")
    } else {
        None
    }
}

fn give_up(app: &AppHandle, why: &str) {
    end(app, |now| now.message = why.into());
    prompt::tell(app, why);
}

/// Only ever called from a click. Downloads, checks the signature, installs and restarts.
pub fn install(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let Some(update) = app.state::<Updates>().now.lock().unwrap().found.clone() else { return };
        if !begin(&app, "installing") {
            return;
        }
        if let Some(why) = busy(&app) {
            return give_up(&app, why);
        }
        let _ = app.emit_to("bar", "bar-notice", "Downloading the update…");
        let bytes = match tauri::async_runtime::block_on(update.download(|_, _| {}, || {})) {
            Ok(bytes) => bytes,
            Err(e) => {
                eprintln!("update download: {e}");
                return give_up(&app, "Couldn't download the update. Try again later.");
            }
        };
        // Something may have been started during the download.
        if let Some(why) = busy(&app) {
            return give_up(&app, why);
        }
        match update.install(bytes) {
            Ok(()) => app.request_restart(),
            Err(e) => {
                eprintln!("update install: {e}");
                give_up(&app, "Couldn't install the update. Try again later.");
            }
        }
    });
}

#[tauri::command]
pub fn get_update(app: AppHandle, updates: State<Updates>) -> View {
    let now = updates.now.lock().unwrap();
    View {
        version: app.package_info().version.to_string(),
        set_up: updates.set_up,
        auto: updates.auto.load(Ordering::Relaxed),
        available: now.found.as_ref().map(|u| u.version.clone()),
        phase: now.phase,
        message: now.message.clone(),
    }
}

#[tauri::command]
pub fn check_update(app: AppHandle) {
    std::thread::spawn(move || check(&app, false));
}

#[tauri::command]
pub fn install_update(app: AppHandle) {
    prompt::clear(&app, "update");
    install(&app);
}

#[tauri::command]
pub fn set_auto_update(app: AppHandle, on: bool) {
    let updates = app.state::<Updates>();
    updates.auto.store(on, Ordering::Relaxed);
    let _ = if on { std::fs::remove_file(&updates.off_file) } else { std::fs::write(&updates.off_file, "") };
    let _ = app.emit("update", ());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_placeholder_address_means_no_updates() {
        assert!(!is_set_up(Some("https://REPLACE-ME.invalid/latest.json")));
        assert!(!is_set_up(None));
        assert!(is_set_up(Some("https://example.com/latest.json")));
    }

    #[test]
    fn checks_by_itself_at_most_once_a_day() {
        assert!(due(None, 1000));
        assert!(!due(Some(1000), 1000 + DAY - 1));
        assert!(due(Some(1000), 1000 + DAY));
        assert!(due(Some(5000), 1000));
    }
}
