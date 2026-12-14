//! A long dictation is worked on while it is still being spoken: it is cut at
//! pauses, each piece is transcribed and cleaned in the background, and the whole
//! text is pasted once at the end. Only the last piece is waited for.

use std::time::Instant;

const RATE: usize = 16_000;
/// A piece is cut at the first pause after this long...
const MIN_PIECE: usize = 5 * RATE;
/// ...and cut at its quietest moment at this length, if there was no pause.
const MAX_PIECE: usize = 10 * RATE;
const PAUSE: usize = RATE * 6 / 10;
/// Below this loudness audio is silence, whatever the rest sounded like.
pub const SILENCE: f32 = 0.004;
/// How much of the text so far is cleaned again when the next piece corrects it.
const TAIL_WORDS: usize = 12;

pub enum Job {
    /// Apply a saved transform to the selected text. Passes through the speech
    /// model's queue so it stays in order with dictations.
    Transform(usize),
    Piece { audio: Vec<f32>, end: Option<End> },
    /// Throw away the pieces of this dictation.
    Cancel,
}

/// Comes with the last piece.
#[derive(Clone, Copy)]
pub struct End {
    /// When the person stopped talking.
    pub stopped: Instant,
    /// How long they talked.
    pub seconds: f32,
    /// What was said is an instruction (command mode), not text to type.
    pub command: bool,
}

/// A piece the speech model is done with.
pub enum Heard {
    Transform(usize),
    Piece {
        text: String,
        error: Option<String>,
        speech_model: &'static str,
        end: Option<End>,
    },
    Cancel,
}

/// Words people stutter. Others, as in "that that" or "very very", may be meant.
const STUTTERS: [&str; 22] = [
    "i", "a", "an", "the", "to", "of", "and", "is", "it", "in", "on", "for", "we", "you", "they", "my",
    "this", "with", "so", "but", "if", "can",
];

/// Removes a word, or two or three words, said twice in a row.
pub fn drop_repeats(text: &str) -> String {
    let plain = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let lines = text.split('\n').map(|line| {
        let mut words: Vec<&str> = line.split(' ').collect();
        for size in [3, 2, 1] {
            let mut i = 0;
            while i + 2 * size <= words.len() {
                let (first, second) = (&words[i..i + size], &words[i + size..i + 2 * size]);
                // A full stop or other mark inside means two real sentences or a list.
                let unbroken = first.iter().all(|w| w.chars().last().is_some_and(|c| c.is_alphanumeric() || (size == 1 && c == ',')));
                let same = first.iter().zip(second).all(|(a, b)| !plain(a).is_empty() && plain(a) == plain(b));
                let stutter = size > 1 || STUTTERS.contains(&plain(first[0]).as_str());
                if unbroken && same && stutter {
                    // Keep the first one's capital and the second one's punctuation.
                    let kept: Vec<&str> = (0..size)
                        .map(|k| if k + 1 == size && plain(second[k]) == plain(first[k]) && size > 1 { second[k] } else if size == 1 { if first[0].starts_with(char::is_uppercase) { first[0].trim_end_matches(',') } else { second[0] } } else { first[k] })
                        .collect();
                    words.splice(i..i + 2 * size, kept);
                } else {
                    i += 1;
                }
            }
        }
        words.join(" ")
    });
    lines.collect::<Vec<_>>().join("\n")
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

/// Where to cut what has been said so far, if it is time to.
pub fn cut(audio: &[f32]) -> Option<usize> {
    cut_between(audio, MIN_PIECE, MAX_PIECE)
}

/// The same for any lengths, in samples: meeting notes use shorter ones.
pub fn cut_between(audio: &[f32], min: usize, max: usize) -> Option<usize> {
    if audio.len() < min {
        return None;
    }
    // A pause is much quieter than the talking around it, however noisy the room.
    if rms(&audio[audio.len() - PAUSE..]) < (rms(audio) * 0.2).max(SILENCE) {
        return Some(audio.len());
    }
    if audio.len() < max {
        return None;
    }
    let step = RATE / 10;
    (audio.len() - min..audio.len() - step * 3)
        .step_by(step)
        .min_by(|&a, &b| rms(&audio[a..a + step * 3]).total_cmp(&rms(&audio[b..b + step * 3])))
        .map(|quietest| quietest + step * 3 / 2)
}

/// Words that may be taking something back.
const TAKING_BACK: [&str; 8] = ["no", "sorry", "actually", "wait", "rather", "nahi", "नहीं", "नाही"];
const TAKING_BACK_PHRASES: [&str; 3] = ["i mean", "scratch that", "make that"];

/// Whether this piece may correct what came before it. Only then is the earlier
/// text cleaned again, because that costs time.
pub fn corrects(piece: &str) -> bool {
    let words: Vec<String> = piece
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| c.is_ascii_punctuation() || c == '।').to_lowercase())
        .collect();
    let text = format!(" {} ", words.join(" "));
    words.iter().any(|w| TAKING_BACK.contains(&w.as_str()))
        || TAKING_BACK_PHRASES.iter().any(|p| text.contains(&format!(" {p} ")))
}

/// Splits off the last sentence (at most `TAIL_WORDS` words), so that "no, Tuesday"
/// in the next piece can still correct what came before the cut.
pub fn split_tail(done: &str) -> (&str, &str) {
    let done = done.trim_end();
    let sentence = done
        .char_indices()
        .zip(done.chars().skip(1))
        .filter(|((_, c), next)| matches!(c, '.' | '?' | '!' | '।') && next.is_whitespace())
        .last()
        .map_or(0, |((i, c), _)| i + c.len_utf8());
    let words: Vec<usize> = done[sentence..]
        .split_whitespace()
        .map(|w| w.as_ptr() as usize - done.as_ptr() as usize)
        .collect();
    let from = words.get(words.len().saturating_sub(TAIL_WORDS)).copied().unwrap_or(done.len());
    (done[..from].trim_end(), &done[from..])
}

pub fn join(first: &str, second: &str) -> String {
    match (first.is_empty(), second.is_empty()) {
        (true, _) => second.into(),
        (_, true) => first.into(),
        _ => format!("{first} {second}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(seconds: f32, loudness: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize).map(|i| if i % 2 == 0 { loudness } else { -loudness }).collect()
    }

    #[test]
    fn cuts_at_a_pause_after_five_seconds_and_not_before() {
        let talk = sound(3.0, 0.1);
        assert_eq!(cut(&[talk.clone(), sound(1.0, 0.001)].concat()), None, "too short");
        assert_eq!(cut(&sound(9.0, 0.1)), None, "still talking");
        let paused = [sound(6.0, 0.1), sound(0.7, 0.01)].concat();
        assert_eq!(cut(&paused), Some(paused.len()), "a pause in a noisy room");
    }

    #[test]
    fn cuts_nonstop_talk_at_its_quietest_moment() {
        let audio = [sound(9.0, 0.1), sound(0.3, 0.03), sound(3.0, 0.1)].concat();
        let at = cut(&audio).unwrap() as f32 / RATE as f32;
        assert!((9.0..9.4).contains(&at), "{at}");
    }

    #[test]
    fn only_a_correction_reopens_the_earlier_text() {
        for piece in ["No, Tuesday.", "sorry I meant the other one", "Actually, at five", "make that six", "नाही, उद्या"] {
            assert!(corrects(piece), "{piece}");
        }
        for piece in ["and then we note it down", "I know the answer", "another nose job", ""] {
            assert!(!corrects(piece), "{piece}");
        }
    }

    #[test]
    fn keeps_the_last_sentence_to_clean_again() {
        assert_eq!(split_tail("I will come. Meet on Monday."), ("I will come.", "Meet on Monday."));
        assert_eq!(split_tail("no full stop here"), ("", "no full stop here"));
        assert_eq!(split_tail("उद्या भेटू। नक्की."), ("उद्या भेटू।", "नक्की."));
        assert_eq!(split_tail(""), ("", ""));
        let long = "word ".repeat(100);
        assert_eq!(split_tail(&long).1.split_whitespace().count(), TAIL_WORDS);
    }

    #[test]
    fn removes_stutters_but_not_meant_repeats() {
        assert_eq!(drop_repeats("I I think we we should go."), "I think we should go.");
        assert_eq!(drop_repeats("I think I think it works."), "I think it works.");
        assert_eq!(drop_repeats("Send it to the, the team."), "Send it to the team.");
        assert_eq!(drop_repeats("It was very very good, and I had had enough of that that day."), "It was very very good, and I had had enough of that that day.");
        assert_eq!(drop_repeats("Come here. Come here."), "Come here. Come here.");
    }
}
