//! How formal the typed text looks, chosen per kind of app. Only capitals and
//! full stops change, never the words, so it costs no time.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::State;

#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    #[default]
    Formal,
    Casual,
    VeryCasual,
}

#[derive(Serialize, Deserialize, Clone, Copy, Default)]
#[serde(default)]
pub struct Tones {
    pub personal: Tone,
    pub work: Tone,
    pub email: Tone,
    pub other: Tone,
}

const PERSONAL: [&str; 6] = ["WhatsApp", "Messages", "Telegram", "Signal", "Discord", "Instagram"];
const WORK: [&str; 3] = ["Slack", "Microsoft Teams", "Google Chat"];
const EMAIL: [&str; 5] = ["Mail", "Microsoft Outlook", "Spark", "Superhuman", "Mimestream"];

impl Tones {
    /// The tone for the app being typed into.
    pub fn of(&self, app: &str) -> Tone {
        // WhatsApp puts an invisible mark in front of its name.
        let app = app.trim_start_matches('\u{200e}');
        let among = |list: &[&str]| list.iter().any(|name| app.eq_ignore_ascii_case(name));
        match () {
            _ if among(&PERSONAL) => self.personal,
            _ if among(&WORK) => self.work,
            _ if among(&EMAIL) => self.email,
            _ => self.other,
        }
    }
}

pub fn apply(tone: Tone, text: &str) -> String {
    if tone == Tone::Formal {
        return text.to_string();
    }
    // Casual: no full stop at the very end.
    let mut text = match text.strip_suffix('.') {
        Some(rest) if !rest.ends_with('.') => rest.to_string(),
        _ => text.to_string(),
    };
    if tone == Tone::VeryCasual {
        text = lower_sentence_starts(&text);
    }
    text
}

/// Small letters where sentences begin, leaving "I" and words such as "API" alone.
fn lower_sentence_starts(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut start = true;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if start && c.is_uppercase() {
            let next = chars.peek().copied().unwrap_or(' ');
            let keep = next.is_uppercase() || (c == 'I' && !next.is_alphabetic());
            if keep {
                out.push(c);
            } else {
                out.extend(c.to_lowercase());
            }
        } else {
            out.push(c);
        }
        if !c.is_whitespace() {
            start = matches!(c, '.' | '!' | '?');
        } else if c == '\n' {
            start = true;
        }
    }
    out
}

pub struct Style(pub PathBuf);

impl Style {
    pub fn load(&self) -> Tones {
        fs::read_to_string(&self.0).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
}

#[tauri::command]
pub fn get_style(style: State<Style>) -> Tones {
    style.load()
}

#[tauri::command]
pub fn save_style(style: State<Style>, tones: Tones) -> Result<(), String> {
    let json = serde_json::to_string(&tones).map_err(|e| e.to_string())?;
    fs::write(&style.0, json).map_err(|e| format!("Could not save: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_only_capitals_and_the_last_full_stop() {
        let text = "Hey there. I think the API is up. Are you free?";
        assert_eq!(apply(Tone::Formal, text), text);
        assert_eq!(apply(Tone::Casual, "See you then."), "See you then");
        assert_eq!(apply(Tone::Casual, "Wait..."), "Wait...");
        assert_eq!(apply(Tone::VeryCasual, text), "hey there. I think the API is up. are you free?");
        assert_eq!(apply(Tone::VeryCasual, "I'm here. It works."), "I'm here. it works");
    }

    #[test]
    fn picks_the_tone_by_app() {
        let tones = Tones { personal: Tone::VeryCasual, work: Tone::Casual, ..Default::default() };
        assert_eq!(tones.of("\u{200e}WhatsApp"), Tone::VeryCasual);
        assert_eq!(tones.of("Slack"), Tone::Casual);
        assert_eq!(tones.of("Code"), Tone::Formal);
    }
}
