//! Counts for the Insights page. Kept long term, so it holds no dictated text:
//! one line per dictation with numbers and the name of the app typed into.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::process::Command;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Record {
    /// Milliseconds since 1970.
    pub time: u64,
    pub words: u32,
    pub seconds: f32,
    /// Words cleanup removed or changed.
    pub fixed: u32,
    pub app: String,
    /// Milliseconds from the end of speaking to the text; 0 if not measured.
    #[serde(default)]
    pub wait_ms: u32,
    /// Names of the models used. Cleanup is empty when it was off.
    #[serde(default)]
    pub speech: String,
    #[serde(default)]
    pub cleanup: String,
    /// Energy this dictation took, in joules; 0 if not measured.
    #[serde(default)]
    pub joules: f32,
}

pub fn words(text: &str) -> u32 {
    text.split_whitespace().count() as u32
}

/// How many words that were heard are no longer in the cleaned text,
/// ignoring capitals and punctuation.
pub fn fixed_words(raw: &str, text: &str) -> u32 {
    let plain = |w: &str| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let mut left: HashMap<String, u32> = HashMap::new();
    for word in text.split_whitespace() {
        *left.entry(plain(word)).or_default() += 1;
    }
    raw.split_whitespace()
        .map(plain)
        .filter(|w| !w.is_empty())
        .filter(|w| match left.get_mut(w) {
            Some(n) if *n > 0 => {
                *n -= 1;
                false
            }
            _ => true,
        })
        .count() as u32
}

/// The name of the app in front, which is where the text will go.
pub fn front_app() -> String {
    let run = |args: &[&str]| {
        Command::new("/usr/bin/lsappinfo")
            .args(args)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default()
    };
    parse_app_name(&run(&["info", "-only", "name", &run(&["front"])]))
}

/// Reads `"LSDisplayName"="Code"`, or from macOS 27 `"Code" ASN:0x0-0x1: (in front)`.
fn parse_app_name(line: &str) -> String {
    line.strip_prefix("\"LSDisplayName\"=\"")
        .or_else(|| line.strip_prefix('"'))
        .and_then(|rest| rest.split('"').next())
        // Nothing to type into: the lock screen.
        .filter(|name| *name != "loginwindow")
        .unwrap_or_default()
        .to_string()
}

pub struct Stats(pub PathBuf);

impl Stats {
    /// True before anything has ever been counted.
    pub fn is_new(&self) -> bool {
        !self.0.exists()
    }

    pub fn add(&self, record: &Record) {
        let Ok(line) = serde_json::to_string(record) else { return };
        let written = OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(&self.0)
            .and_then(|mut f| writeln!(f, "{line}"));
        if written.is_err() {
            eprintln!("could not save insights");
        }
    }

    pub fn list(&self) -> Vec<Record> {
        fs::read_to_string(&self.0)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    }

    pub fn clear(&self) {
        // An empty file, not a missing one, so history is not counted again.
        let _ = fs::write(&self.0, "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_what_cleanup_changed() {
        assert_eq!(fixed_words("um let's meet at 2 uh actually 3", "Let's meet at 3."), 4);
        assert_eq!(fixed_words("hello there", "Hello there."), 0);
    }

    #[test]
    fn reads_the_app_name() {
        assert_eq!(parse_app_name("\"LSDisplayName\"=\"Google Chrome\""), "Google Chrome");
        assert_eq!(parse_app_name("\"Code\" ASN:0x0-0x61061: (in front) \n    bundleID=[ NULL ]"), "Code");
        assert_eq!(parse_app_name("\"loginwindow\" ASN:0x0 (in front)"), "");
    }

    #[test]
    fn appends_and_clears() {
        let file = std::env::temp_dir().join(format!("vf-stats-{}.jsonl", std::process::id()));
        let stats = Stats(file.clone());
        assert!(stats.is_new());
        let record = Record { time: 1, words: 3, seconds: 2.0, fixed: 1, app: "Code".into(), ..Default::default() };
        stats.add(&record);
        stats.add(&record);
        assert_eq!(stats.list().len(), 2);
        stats.clear();
        assert!(stats.list().is_empty() && !stats.is_new());
        fs::remove_file(file).unwrap();
    }
}
