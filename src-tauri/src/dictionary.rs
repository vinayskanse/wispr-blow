//! The user's own names and terms, applied to the finished text so it works with
//! cleanup on or off. Single words match exactly; names of two or more words
//! also match by sound, because a speech model spells them differently each time.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Term {
    /// The correct spelling.
    pub word: String,
    /// Other ways it gets transcribed.
    #[serde(default)]
    pub heard: Vec<String>,
}

pub struct Dictionary(pub PathBuf);

impl Dictionary {
    pub fn list(&self) -> Vec<Term> {
        std::fs::read_to_string(&self.0)
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, terms: &[Term]) -> Result<(), String> {
        let json = serde_json::to_string_pretty(terms).map_err(|e| e.to_string())?;
        std::fs::write(&self.0, json).map_err(|e| format!("Could not save the dictionary: {e}"))
    }

    pub fn apply(&self, text: &str) -> String {
        apply(&self.list(), text)
    }
}

fn key(word: &str) -> String {
    word.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// Roughly how letters sound: similar consonants merged, later vowels dropped.
fn sound(letters: &str) -> Vec<char> {
    let letters = letters.replace("sh", "s").replace("ph", "f").replace("ck", "k");
    let mut out: Vec<char> = Vec::new();
    for (i, c) in letters.chars().enumerate() {
        let c = match c {
            'c' | 'q' => 'k',
            'z' => 's',
            'd' => 't',
            'w' => 'v',
            other => other,
        };
        if (i == 0 || !"aeiouyh".contains(c)) && out.last() != Some(&c) {
            out.push(c);
        }
    }
    out
}

/// Number of single-letter edits between two sounds.
fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (diagonal + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            diagonal = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// The stretch of words that sounds most like the name, if any is close enough.
/// Short sounds are left alone: too many ordinary words share them.
fn sounds_like(tokens: &[Token], name: &str) -> Option<usize> {
    let parts = name.split_whitespace().count();
    let target = key(name);
    let wanted = sound(&target);
    if parts < 2 || wanted.len() < 5 {
        return None;
    }
    let allowed = usize::from(wanted.len() >= 8);

    let mut joined = String::new();
    let mut best: Option<(usize, usize, usize)> = None; // (edits, length gap, words)
    for (i, token) in tokens.iter().take(parts + 3).enumerate() {
        if i > 0 && (!tokens[i - 1].after.is_empty() || !token.before.is_empty()) {
            break;
        }
        joined.push_str(&key(token.core));
        let heard = sound(&joined);
        let edits = distance(&heard, &wanted);
        if edits <= allowed && heard.first() == wanted.first() {
            let candidate = (edits, joined.len().abs_diff(target.len()), i + 1);
            best = Some(best.map_or(candidate, |b| b.min(candidate)));
        }
    }
    best.map(|b| b.2)
}

/// A word, split from the space before it and the punctuation around it.
struct Token<'a> {
    space: &'a str,
    before: &'a str,
    core: &'a str,
    after: &'a str,
}

fn tokens(text: &str) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let start = rest.find(|c: char| !c.is_whitespace()).unwrap_or(rest.len());
        let (space, tail) = rest.split_at(start);
        let end = tail.find(char::is_whitespace).unwrap_or(tail.len());
        let (word, tail) = tail.split_at(end);
        rest = tail;

        let first = word.find(char::is_alphanumeric).unwrap_or(word.len());
        let (before, word) = word.split_at(first);
        let last = word
            .char_indices()
            .rfind(|(_, c)| c.is_alphanumeric())
            .map_or(0, |(i, c)| i + c.len_utf8());
        let (mut core, mut after) = word.split_at(last);
        // "Vinay's" is the name followed by "'s".
        for suffix in ["'s", "’s"] {
            if let Some(stem) = core.strip_suffix(suffix) {
                after = &word[stem.len()..];
                core = stem;
            }
        }
        out.push(Token { space, before, core, after });
    }
    out
}

/// How many tokens from the start spell `target`, with no punctuation between them.
fn span(tokens: &[Token], target: &str) -> Option<usize> {
    let mut joined = String::new();
    for (i, token) in tokens.iter().enumerate() {
        if i > 0 && (!tokens[i - 1].after.is_empty() || !token.before.is_empty()) {
            return None;
        }
        joined.push_str(&key(token.core));
        if joined == target {
            return Some(i + 1);
        }
        if !target.starts_with(&joined) {
            return None;
        }
    }
    None
}

pub fn apply(terms: &[Term], text: &str) -> String {
    // (letters to look for, what to write, most words it may span)
    let mut patterns = Vec::new();
    for term in terms.iter().filter(|t| !key(&t.word).is_empty()) {
        let word = term.word.trim();
        // "VoiceInk" may be heard as two words; "Notable" must not eat "not able".
        let camel = word.chars().skip(1).any(char::is_uppercase) && word.chars().any(char::is_lowercase);
        let words = word.split_whitespace().count();
        patterns.push((key(word), word, if camel { words + 2 } else { words }));
        for heard in &term.heard {
            if !key(heard).is_empty() {
                patterns.push((key(heard), word, heard.split_whitespace().count()));
            }
        }
    }

    let tokens = tokens(text);
    let mut out = String::new();
    let mut i = 0;
    while i < tokens.len() {
        // The longest match wins.
        let found = patterns
            .iter()
            .filter_map(|(target, word, most)| {
                span(&tokens[i..], target).filter(|n| n <= most).map(|n| (n, *word))
            })
            .max_by_key(|&(n, _)| n)
            .or_else(|| {
                terms
                    .iter()
                    .find_map(|t| sounds_like(&tokens[i..], t.word.trim()).map(|n| (n, t.word.trim())))
            });
        let first = &tokens[i];
        out.push_str(first.space);
        out.push_str(first.before);
        let (length, word) = found.unwrap_or((1, first.core));
        out.push_str(word);
        out.push_str(tokens[i + length - 1].after);
        i += length;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term(word: &str, heard: &[&str]) -> Term {
        Term { word: word.into(), heard: heard.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn fixes_spelling_and_heard_forms() {
        let terms = [term("Tauri", &["tori", "tow ree"]), term("VoiceInk", &[]), term("Vinay", &["vee nay"])];
        assert_eq!(apply(&terms, "tauri, Tori and tow ree."), "Tauri, Tauri and Tauri.");
        assert_eq!(apply(&terms, "I tried voice ink (voiceink)."), "I tried VoiceInk (VoiceInk).");
        assert_eq!(apply(&terms, "vee nay's laptop"), "Vinay's laptop");
    }

    #[test]
    fn matches_a_full_name_by_sound() {
        let terms = [term("Meera Sudhakar Bansal", &[])];
        for heard in ["Mira Sutakar Bansal", "Meerasudhakarbansal", "meera sudakar ban sell", "Mera Shudhakar Pansal"] {
            let text = format!("I am {heard} and I agree.");
            assert_eq!(apply(&terms, &text), "I am Meera Sudhakar Bansal and I agree.", "{heard}");
        }
        assert_eq!(apply(&terms, "More sugar bans a lot."), "More sugar bans a lot.");
        // One word never matches by sound.
        assert_eq!(apply(&[term("Meera", &[])], "a mirror"), "a mirror");
    }

    #[test]
    fn leaves_other_text_alone() {
        let terms = [term("Notable", &[]), term("Ann", &[])];
        assert_eq!(apply(&terms, "I am not able to.\n\nAnnual plan"), "I am not able to.\n\nAnnual plan");
        assert_eq!(apply(&[term("VoiceInk", &[])], "voice. Ink"), "voice. Ink");
        assert_eq!(apply(&[], "  hello  there "), "  hello  there ");
    }
}
