//! Short phrases that expand to longer text: say "my email" and the address is
//! typed. Applied last, so the expansion is typed exactly as saved.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Snippet {
    /// What you say.
    pub trigger: String,
    /// What gets typed.
    pub text: String,
}

pub struct Snippets(pub PathBuf);

impl Snippets {
    pub fn list(&self) -> Vec<Snippet> {
        std::fs::read_to_string(&self.0)
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, snippets: &[Snippet]) -> Result<(), String> {
        let json = serde_json::to_string_pretty(snippets).map_err(|e| e.to_string())?;
        std::fs::write(&self.0, json).map_err(|e| format!("Could not save snippets: {e}"))
    }

    pub fn apply(&self, text: &str) -> String {
        apply(&self.list(), text)
    }
}

fn key(word: &str) -> String {
    word.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(key).filter(|w| !w.is_empty()).collect()
}

/// A word of the text with where it sits.
struct Spot {
    key: String,
    start: usize,
    end: usize,
}

fn spots(text: &str) -> Vec<Spot> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices().chain(std::iter::once((text.len(), ' '))) {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some(i),
            (true, Some(s)) => {
                // Punctuation stuck to the word is not part of it.
                let token = &text[s..i];
                let trimmed = token.trim_matches(|c: char| !c.is_alphanumeric());
                if !trimmed.is_empty() {
                    let start = s + token.find(trimmed).unwrap_or(0);
                    out.push(Spot { key: key(trimmed), start, end: start + trimmed.len() });
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

pub fn apply(snippets: &[Snippet], text: &str) -> String {
    // Longer phrases first, so "my work email" wins over "my email".
    let mut ordered: Vec<(Vec<String>, &str)> = snippets
        .iter()
        .map(|s| (words(&s.trigger), s.text.as_str()))
        .filter(|(w, _)| !w.is_empty())
        .collect();
    ordered.sort_by_key(|(w, _)| std::cmp::Reverse(w.len()));

    let found = spots(text);
    let mut out = String::new();
    let mut at = 0; // How much of the text has been copied.
    let mut i = 0;
    while i < found.len() {
        let hit = ordered.iter().find(|(w, _)| {
            found.len() - i >= w.len() && w.iter().zip(&found[i..]).all(|(a, b)| *a == b.key)
        });
        let Some((w, expansion)) = hit else {
            i += 1;
            continue;
        };
        let last = &found[i + w.len() - 1];
        out.push_str(&text[at..found[i].start]);
        out.push_str(expansion);
        // The full stop cleanup adds after a phrase would only get in the way.
        at = last.end;
        let rest = &text[at..];
        let punctuation = rest.chars().take_while(|c| ".,!?;:".contains(*c)).count();
        let at_end = rest[punctuation..].trim().is_empty();
        if at_end || expansion.ends_with(['.', '!', '?']) {
            at += rest.chars().take(punctuation).map(char::len_utf8).sum::<usize>();
        }
        i += w.len();
    }
    out.push_str(&text[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snippet(trigger: &str, text: &str) -> Snippet {
        Snippet { trigger: trigger.into(), text: text.into() }
    }

    #[test]
    fn expands_a_phrase_anywhere_ignoring_case_and_punctuation() {
        let all = [snippet("my email", "vinay@example.com")];
        assert_eq!(apply(&all, "My email."), "vinay@example.com");
        assert_eq!(apply(&all, "Send it to my email, please."), "Send it to vinay@example.com, please.");
    }

    #[test]
    fn leaves_other_words_alone() {
        let all = [snippet("my email", "vinay@example.com")];
        assert_eq!(apply(&all, "my emails are full"), "my emails are full");
        assert_eq!(apply(&all, "nothing here"), "nothing here");
    }

    #[test]
    fn longer_phrases_win_and_text_is_kept_exactly() {
        let all = [snippet("my email", "a@x.com"), snippet("my work email", "Vinay <p@work.com>\nThanks,\nVinay")];
        assert_eq!(apply(&all, "my work email"), "Vinay <p@work.com>\nThanks,\nVinay");
    }
}
