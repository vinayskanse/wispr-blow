//! Past dictations, kept on this Mac for a week.

use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const KEEP_MS: u64 = 7 * 24 * 60 * 60 * 1000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Entry {
    /// Milliseconds since 1970; also identifies the entry.
    pub time: u64,
    pub text: String,
    /// What was heard, empty if cleanup changed nothing.
    #[serde(default)]
    pub raw: String,
    /// How long the recording was.
    #[serde(default)]
    pub seconds: f32,
}

pub struct History {
    file: PathBuf,
    lock: Mutex<()>,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

impl History {
    pub fn new(file: PathBuf) -> Self {
        let history = History { file, lock: Mutex::new(()) };
        history.change(|_| {}); // drops anything that expired while the app was closed
        history
    }

    pub fn add(&self, text: &str, raw: &str, seconds: f32) {
        let entry = Entry { time: now(), text: text.into(), raw: raw.into(), seconds };
        self.change(|entries| entries.push(entry));
    }

    pub fn delete(&self, time: u64) {
        self.change(|entries| entries.retain(|e| e.time != time));
    }

    pub fn clear(&self) {
        self.change(Vec::clear);
    }

    /// Newest first.
    pub fn list(&self) -> Vec<Entry> {
        let mut entries = self.change(|_| {});
        entries.reverse();
        entries
    }

    /// Reads, drops expired entries, applies the change and saves. One entry per line.
    fn change(&self, edit: impl FnOnce(&mut Vec<Entry>)) -> Vec<Entry> {
        let _guard = self.lock.lock().unwrap();
        let saved = fs::read_to_string(&self.file).unwrap_or_default();
        let mut entries: Vec<Entry> =
            saved.lines().filter_map(|line| serde_json::from_str(line).ok()).collect();
        let oldest = now().saturating_sub(KEEP_MS);
        entries.retain(|e| e.time >= oldest);
        edit(&mut entries);

        let text: String = entries
            .iter()
            .filter_map(|e| serde_json::to_string(e).ok())
            .map(|line| line + "\n")
            .collect();
        if text != saved {
            // Write beside the file and rename, so a crash cannot lose it. Owner-only.
            let part = self.file.with_extension("part");
            let written = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&part)
                .and_then(|mut f| f.write_all(text.as_bytes()));
            if written.and_then(|()| fs::rename(&part, &self.file)).is_err() {
                eprintln!("could not save history");
            }
        }
        entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_week_newest_first_and_deletes() {
        let file = std::env::temp_dir().join(format!("vf-history-{}.jsonl", std::process::id()));
        let old = Entry { time: now() - KEEP_MS - 1000, text: "old".into(), raw: String::new(), seconds: 0.0 };
        fs::write(&file, serde_json::to_string(&old).unwrap() + "\nnot json\n").unwrap();
        let history = History::new(file.clone());
        assert!(history.list().is_empty());

        history.add("first", "", 1.0);
        std::thread::sleep(std::time::Duration::from_millis(2));
        history.add("second", "um second", 2.0);
        let entries = history.list();
        assert_eq!(entries.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["second", "first"]);

        history.delete(entries[0].time);
        assert_eq!(history.list().len(), 1);
        history.clear();
        assert!(history.list().is_empty());
        fs::remove_file(file).unwrap();
    }
}
