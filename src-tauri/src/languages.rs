//! The languages the person speaks. They decide which speech model is used and
//! keep it from guessing a language nobody here talks. The first one is the main one.

use std::path::Path;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::catalog::{self, Entry};
use crate::settings::Settings;

/// Empty until the person has chosen.
pub fn load(file: &Path) -> Vec<String> {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|code| !code.is_empty())
        .map(String::from)
        .collect()
}

fn covers(entry: &Entry, spoken: &[String]) -> bool {
    spoken.iter().all(|code| entry.languages.contains(&code.as_str()))
}

/// The average published error rate over these languages (lower is better).
fn error(entry: &Entry, spoken: &[String]) -> f32 {
    let one = |code: &String| entry.errors.iter().find(|(c, _)| c == code).map_or(100.0, |(_, e)| *e);
    spoken.iter().map(one).sum::<f32>() / spoken.len().max(1) as f32
}

/// The speech model for these languages: the small fast ones when they will do,
/// otherwise the most accurate one that knows them all and fits this Mac.
pub fn pick(spoken: &[String], memory_mb: u64) -> &'static Entry {
    if spoken.iter().all(|c| c == "en") {
        return catalog::speech("parakeet-unified-en");
    }
    let european = catalog::speech("parakeet-v3");
    if covers(european, spoken) {
        return european;
    }
    catalog::SPEECH
        .iter()
        .filter(|m| covers(m, spoken) && crate::models::fits(m, memory_mb))
        .min_by(|a, b| error(a, spoken).total_cmp(&error(b, spoken)))
        .unwrap_or_else(|| catalog::speech("whisper-small"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// What is saved now.
    chosen: Vec<String>,
    /// The model the asked-about languages would use.
    model: &'static str,
    megabytes: u64,
    installed: bool,
    /// The speech model already chosen, which other languages do not change.
    using: Option<&'static str>,
    /// Whether that model knows all the asked-about languages.
    covered: bool,
}

fn current(settings: &Settings) -> &'static Entry {
    catalog::speech(&settings.model.lock().unwrap())
}

#[tauri::command]
pub fn language_plan(codes: Vec<String>, settings: State<Settings>) -> Plan {
    let entry = pick(&codes, crate::models::memory_mb());
    Plan {
        chosen: settings.languages.lock().unwrap().clone(),
        model: entry.name,
        megabytes: entry.bytes / 1_000_000,
        installed: settings.model_dir.join(entry.file).exists(),
        using: settings.model_file.exists().then(|| current(&settings).name),
        covered: codes.iter().all(|c| current(&settings).languages.contains(&c.as_str())),
    }
}

/// Saves the choice and gets the model for these languages. It is switched to only while
/// no speech model has been chosen: after that the choice is the person's alone.
#[tauri::command]
pub fn set_languages(app: AppHandle, codes: Vec<String>) -> Result<(), String> {
    if codes.is_empty() || !codes.iter().all(|c| c.chars().all(|c| c.is_ascii_lowercase())) {
        return Err("Choose at least one language.".into());
    }
    let settings = app.state::<Settings>();
    std::fs::write(&settings.languages_file, codes.join(",")).map_err(|e| format!("Could not save: {e}"))?;
    *settings.languages.lock().unwrap() = codes.clone();
    let entry = pick(&codes, crate::models::memory_mb());
    if !settings.model_file.exists() {
        crate::models::choose_model(app.clone(), "speech".into(), entry.id.into())
    } else if !settings.model_dir.join(entry.file).exists() {
        crate::models::download_model(app.clone(), "speech".into(), entry.id.into())
    } else {
        Ok(())
    }
}

/// After a quit before the model was in place: carry on downloading it.
pub fn resume(app: &AppHandle) {
    let settings = app.state::<Settings>();
    let spoken = settings.languages.lock().unwrap().clone();
    let entry = if settings.model_file.exists() {
        current(&settings)
    } else if spoken.is_empty() {
        return;
    } else {
        pick(&spoken, crate::models::memory_mb())
    };
    if !settings.model_file.exists() || !settings.model_dir.join(entry.file).exists() {
        let _ = crate::models::choose_model(app.clone(), "speech".into(), entry.id.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(codes: &[&str]) -> &'static str {
        pick(&codes.iter().map(|c| c.to_string()).collect::<Vec<_>>(), 16_384).id
    }

    #[test]
    fn picks_a_model_that_knows_every_chosen_language() {
        assert_eq!(id(&["en"]), "parakeet-unified-en");
        assert_eq!(id(&["en", "de"]), "parakeet-v3");
        assert!(id(&["en", "mr"]).starts_with("whisper"));
        assert!(catalog::speech(id(&["hi", "en"])).languages.contains(&"hi"));
    }
}
