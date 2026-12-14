//! A scratchpad for longer text. Notes are written or dictated into the window.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Note {
    /// When it was made, in milliseconds. 0 means "new".
    pub id: u64,
    pub body: String,
    /// Empty until the person names it; the first line is shown instead.
    #[serde(default)]
    pub title: String,
    /// When it last changed, in milliseconds.
    #[serde(default)]
    pub updated: u64,
}

pub struct Notes(pub PathBuf);

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

impl Notes {
    /// Newest change first.
    pub fn list(&self) -> Vec<Note> {
        let mut notes: Vec<Note> = std::fs::read_to_string(&self.0)
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        notes.sort_by_key(|n| std::cmp::Reverse(n.updated));
        notes
    }

    fn write(&self, notes: &[Note]) -> Result<(), String> {
        let json = serde_json::to_string_pretty(notes).map_err(|e| e.to_string())?;
        std::fs::write(&self.0, json).map_err(|e| format!("Could not save the note: {e}"))
    }

    /// Adds a note or changes the one with this id.
    pub fn save(&self, id: u64, body: String) -> Result<Note, String> {
        let mut notes = self.list();
        let stamp = now();
        let title = notes.iter().find(|n| n.id == id).map(|n| n.title.clone()).unwrap_or_default();
        let note = Note { id: if id == 0 { stamp } else { id }, body, title, updated: stamp };
        match notes.iter_mut().find(|n| n.id == note.id) {
            Some(old) => *old = note.clone(),
            None => notes.push(note.clone()),
        }
        self.write(&notes)?;
        Ok(note)
    }

    /// Renaming leaves the note where it is in the list.
    pub fn rename(&self, id: u64, title: String) -> Result<(), String> {
        let mut notes = self.list();
        if let Some(note) = notes.iter_mut().find(|n| n.id == id) {
            note.title = title;
        }
        self.write(&notes)
    }

    pub fn delete(&self, id: u64) -> Result<(), String> {
        let notes: Vec<Note> = self.list().into_iter().filter(|n| n.id != id).collect();
        self.write(&notes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_edits_and_deletes_with_newest_first() {
        let file = std::env::temp_dir().join(format!("vf-notes-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let notes = Notes(file.clone());
        let first = notes.save(0, "one".into()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
        let second = notes.save(0, "two".into()).unwrap();
        assert_eq!(notes.list().iter().map(|n| n.body.as_str()).collect::<Vec<_>>(), ["two", "one"]);
        std::thread::sleep(std::time::Duration::from_millis(3));
        notes.save(first.id, "one, edited".into()).unwrap();
        assert_eq!(notes.list()[0].body, "one, edited");
        notes.delete(second.id).unwrap();
        assert_eq!(notes.list().len(), 1);
        let _ = std::fs::remove_file(file);
    }
}
