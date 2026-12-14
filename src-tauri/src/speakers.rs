//! Telling apart the people heard through the Mac's sound. One stream runs for the
//! whole meeting, so a voice keeps its number from start to end.

use std::ops::Range;
use std::path::Path;

use transcribe_cpp::{
    DiarizeExtension, DiarizeOptions, DiarizeSession, DiarizeStream, DiarizeUpdate, Model,
    SortformerDiarizeOptions, SortformerPreset,
};

/// Samples in a millisecond of 16 kHz audio.
const MS: usize = 16;
/// Silences within one voice shorter than this do not end its turn.
const BREATH: usize = 500 * MS;
/// Anything shorter is a flicker or an "mm-hm", not a turn of its own.
const MIN_TURN: usize = 600 * MS;

/// A stretch of audio in which one voice speaks: (start, end, speaker), in ms.
type Span = (i64, i64, i32);

pub fn load(path: &Path) -> Result<DiarizeSession, String> {
    Model::load(path)
        .and_then(|model| model.diarize_session())
        .map_err(|e| format!("Could not load the speaker model: {e}"))
}

pub struct Speakers<'s> {
    stream: DiarizeStream<'s>,
    /// Every turn since the meeting began.
    spans: Vec<Span>,
}

impl<'s> Speakers<'s> {
    pub fn new(session: &'s mut DiarizeSession) -> Result<Self, String> {
        // About a second behind the sound, so the words are not kept waiting.
        let options = DiarizeOptions {
            family: Some(DiarizeExtension::Sortformer(SortformerDiarizeOptions {
                preset: Some(SortformerPreset::LowLatency),
            })),
        };
        let stream = session.stream(&options).map_err(failed)?;
        Ok(Speakers { stream, spans: Vec::new() })
    }

    /// Takes all of the Mac's sound in order, silences too: times are counted from it.
    pub fn hear(&mut self, audio: &[f32]) -> Result<(), String> {
        let _working = crate::energy::working();
        let update = self.stream.feed(audio).map_err(failed)?;
        self.keep(update);
        Ok(())
    }

    /// Works through what is left, at the end of the meeting.
    pub fn finish(&mut self) -> Result<(), String> {
        let _working = crate::energy::working();
        let update = self.stream.flush().map_err(failed)?;
        self.keep(update);
        Ok(())
    }

    fn keep(&mut self, update: DiarizeUpdate) {
        self.spans = update.segments.iter().map(|s| (s.t0_ms, s.t1_ms, s.speaker_id)).collect();
    }

    /// Who speaks when in the `len` samples that start at sample `from`.
    pub fn turns(&self, from: usize, len: usize) -> Vec<(Range<usize>, u8)> {
        turns(&self.spans, from, len)
    }
}

fn failed(e: transcribe_cpp::Error) -> String {
    format!("Could not tell the speakers apart: {e}")
}

/// Cuts a chunk into one piece per turn. The pieces cover all of it, so that no
/// words are lost; speaker 0 means nobody was recognised.
fn turns(spans: &[Span], from: usize, len: usize) -> Vec<(Range<usize>, u8)> {
    // The part of each span that falls inside the chunk, counted from its start.
    let mut heard: Vec<(usize, usize, u8)> = spans
        .iter()
        .filter_map(|&(t0, t1, speaker)| {
            let place = |ms: i64| (ms.max(0) as usize * MS).saturating_sub(from).min(len);
            let (start, end) = (place(t0), place(t1));
            (end > start).then_some((start, end, speaker as u8))
        })
        .collect();
    heard.sort_by_key(|&(start, _, speaker)| (speaker, start));
    heard.dedup_by(|next, last| {
        let same = next.2 == last.2 && next.0 <= last.1 + BREATH;
        if same {
            last.1 = last.1.max(next.1);
        }
        same
    });
    let longest = heard.iter().max_by_key(|h| h.1 - h.0).map_or(0, |h| h.2);
    heard.retain(|h| h.1 - h.0 >= MIN_TURN);
    heard.sort_by_key(|h| h.0);
    // Someone talking over another, and done before them, stays inside their turn.
    heard.dedup_by(|next, last| {
        let inside = next.2 == last.2 || next.1 <= last.1;
        if inside {
            last.1 = last.1.max(next.1);
        }
        inside
    });
    if heard.is_empty() {
        return vec![(0..len, longest)];
    }
    let mut start = 0;
    (0..heard.len())
        .map(|i| {
            // Cut halfway through the silence, or the overlap, between two turns.
            let end = heard.get(i + 1).map_or(len, |next| ((heard[i].1 + next.0) / 2).clamp(start, len));
            let piece = (start..end, heard[i].2);
            start = end;
            piece
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: usize = 1000 * MS;

    #[test]
    fn a_chunk_is_cut_between_voices_and_none_of_it_is_dropped() {
        // Grouped by speaker, as the model gives them.
        let spans = [(100, 3000, 1), (7200, 9000, 1), (4000, 7000, 2)];
        assert_eq!(turns(&spans, 0, 10 * S), [(0..3500 * MS, 1), (3500 * MS..7100 * MS, 2), (7100 * MS..10 * S, 1)]);
    }

    #[test]
    fn times_are_counted_from_the_start_of_the_meeting() {
        let spans = [(0, 20_000, 1), (21_000, 26_000, 2)];
        assert_eq!(turns(&spans, 18 * S, 8 * S), [(0..2500 * MS, 1), (2500 * MS..8 * S, 2)]);
    }

    #[test]
    fn breaths_flickers_and_interjections_do_not_make_new_lines() {
        let spans = [(0, 2000, 1), (2300, 8000, 1), (4000, 4900, 2), (8100, 8120, 3)];
        assert_eq!(turns(&spans, 0, 9 * S), [(0..9 * S, 1)]);
    }

    #[test]
    fn a_short_answer_alone_still_has_its_speaker() {
        assert_eq!(turns(&[(100, 500, 2)], 0, 6 * S), [(0..6 * S, 2)]);
        assert_eq!(turns(&[], 0, 6 * S), [(0..6 * S, 0)]);
    }
}
