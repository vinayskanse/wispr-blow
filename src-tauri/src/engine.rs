//! Speech to text: keeps the chosen model loaded while the app runs. On the
//! very first start the default model is downloaded for it.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use transcribe_cpp::{Model, RunOptions, Session};

use crate::catalog::{self, Entry};
use crate::dictation::{self, Heard, Job};

pub fn model(id: &str) -> &'static Entry {
    catalog::speech(id)
}

pub fn load(path: &Path) -> Result<Session, String> {
    Model::load(path)
        .and_then(|model| model.session())
        .map_err(|e| format!("Could not load the speech model: {e}"))
}

/// `spoken` are the languages the person talks that this model knows, the main one
/// first. One is pinned. With several the model guesses, and a guess outside the
/// list is run again as the main language.
pub fn transcribe(session: &mut Session, audio: &[f32], spoken: &[String]) -> Result<String, String> {
    let _working = crate::energy::working();
    let mut run = |language: Option<&String>| {
        session.run(audio, &RunOptions { language: language.cloned(), ..Default::default() })
    };
    let pinned = spoken.first().filter(|_| spoken.len() == 1);
    // Some models take no language hint; they still transcribe without one.
    let mut result = run(pinned).or_else(|_| run(None)).map_err(|e| format!("Transcription failed: {e}"))?;
    if pinned.is_none()
        && let Some(heard) = result.language.as_ref()
        && !spoken.contains(heard)
        && let Some(instead) = instead_of(heard, spoken)
        && let Ok(again) = run(Some(instead))
    {
        result = again;
    }
    Ok(result.text.trim().to_string())
}

/// What to run a clip as again when the model heard a language nobody ticked: a
/// ticked one written in the same letters (Marathi is often taken for Hindi), or
/// else the main one.
fn instead_of<'a>(heard: &str, spoken: &'a [String]) -> Option<&'a String> {
    const DEVANAGARI: [&str; 4] = ["hi", "mr", "ne", "sa"];
    let devanagari = |code: &str| DEVANAGARI.contains(&code);
    spoken.iter().find(|c| devanagari(heard) && devanagari(c)).or_else(|| spoken.first())
}

/// The chosen languages that this model knows.
pub fn usable(model: &Entry, spoken: &Mutex<Vec<String>>) -> Vec<String> {
    spoken.lock().unwrap().iter().filter(|c| model.languages.contains(&c.as_str())).cloned().collect()
}

/// Loads the model and runs one silent clip, so the first real dictation is fast.
fn load_warm(dir: &Path, model: &Entry) -> Result<Session, String> {
    let mut session = load(&dir.join(model.file))?;
    transcribe(&mut session, &[0.0; 16_000], &[])?;
    Ok(session)
}

/// Runs forever on its own thread, keeping the chosen model loaded and
/// swapping it when the choice changes. `on_load` gets `None` when loading
/// starts and the outcome when it ends; `on_heard` gets each piece's text (or error).
pub fn worker(
    model_dir: PathBuf,
    chosen: Arc<Mutex<String>>,
    spoken: Arc<Mutex<Vec<String>>>,
    jobs: Receiver<Job>,
    on_load: impl Fn(Option<Result<(), String>>),
    // Asks for the chosen model to be downloaded.
    on_missing: impl Fn(&'static Entry),
    on_heard: impl Fn(Heard),
) {
    let mut loaded: Option<(&str, Session)> = None;
    let mut failed: Option<&str> = None;
    // The model already asked for, so it is asked for once.
    let mut asked: Option<&str> = None;
    loop {
        let want = model(&chosen.lock().unwrap());
        // After a failure, only a new choice or a dictation tries again.
        let wanted = loaded.as_ref().is_none_or(|(id, _)| *id != want.id);
        if wanted && !model_dir.join(want.file).exists() {
            if asked != Some(want.id) {
                asked = Some(want.id);
                on_load(None);
                on_missing(want);
            }
        } else if wanted && failed != Some(want.id) {
            loaded = None; // free the old model first
            on_load(None);
            let outcome = load_warm(&model_dir, want);
            match outcome {
                Ok(session) => {
                    loaded = Some((want.id, session));
                    failed = None;
                    on_load(Some(Ok(())));
                }
                Err(e) => {
                    failed = Some(want.id);
                    on_load(Some(Err(e)));
                }
            }
        }
        let (audio, end) = match jobs.recv_timeout(Duration::from_millis(500)) {
            Ok(Job::Piece { audio, end }) => (audio, end),
            Ok(Job::Cancel) => {
                on_heard(Heard::Cancel);
                continue;
            }
            Ok(Job::Transform(n)) => {
                on_heard(Heard::Transform(n));
                continue;
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let (result, speech_model) = match loaded.as_mut() {
            // A silent leftover only makes the model invent words.
            Some((id, _)) if audio.iter().all(|s| s.abs() < dictation::SILENCE) => (Ok(String::new()), model(id).id),
            Some((id, session)) => {
                let result = transcribe(session, &audio, &usable(model(id), &spoken));
                (result, model(id).id)
            }
            None => {
                failed = None;
                asked = None;
                (Err("The speech model is not loaded. Try again.".to_string()), "")
            }
        };
        let (text, error) = match result {
            Ok(text) => (text, None),
            Err(e) => (String::new(), Some(e)),
        };
        on_heard(Heard::Piece { text, error, speech_model, end });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrong_guess_is_rerun_in_the_closest_ticked_language() {
        let spoken = ["en".to_string(), "mr".to_string()];
        assert_eq!(instead_of("hi", &spoken).unwrap(), "mr");
        assert_eq!(instead_of("zh", &spoken).unwrap(), "en");
    }

    /// Downloads one speech model, runs it on a spoken sample and reports its memory and speed.
    /// VF_ID=whisper-small VF_DIR=/tmp/m VF_WAV=sample.wav cargo test --release measures_a_speech_model -- --ignored --nocapture
    #[test]
    #[ignore]
    fn measures_a_speech_model() {
        let entry = catalog::speech(&std::env::var("VF_ID").unwrap());
        let dir = PathBuf::from(std::env::var("VF_DIR").unwrap());
        let mut reader = hound::WavReader::open(std::env::var("VF_WAV").unwrap()).unwrap();
        let audio: Vec<f32> = reader.samples::<f32>().map(Result::unwrap).collect();
        let me = std::process::id();

        if !dir.join(entry.file).exists() {
            let never = std::sync::atomic::AtomicBool::new(false);
            crate::downloads::fetch(entry, &dir, &never, |_| {}).unwrap();
        }
        let before = crate::measure::tree_mb(me);
        let mut session = load(&dir.join(entry.file)).unwrap();
        transcribe(&mut session, &[0.0; 16_000], &[]).unwrap();
        let loaded = crate::measure::tree_mb(me);
        let mut times = Vec::new();
        let mut text = String::new();
        for _ in 0..3 {
            let start = std::time::Instant::now();
            // VF_LANG=en,hi: the languages a person ticked.
            let spoken: Vec<String> = std::env::var("VF_LANG").unwrap_or_default().split_terminator(',').map(String::from).collect();
            text = transcribe(&mut session, &audio, &spoken).unwrap();
            times.push(start.elapsed().as_secs_f32());
        }
        let after = crate::measure::tree_mb(me);
        let seconds = audio.len() as f32 / 16_000.0;
        println!("RESULT {} | memory MB: {} | audio {:.1}s | work {:.2}s {:.2}s {:.2}s", entry.id, after.max(loaded) - before, seconds, times[0], times[1], times[2]);
        println!("TEXT {text}");
        assert!(!text.is_empty());
    }
}
