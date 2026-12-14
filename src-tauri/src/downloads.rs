//! Downloads models in the background, with progress and the option to resume
//! after a cancel or a lost connection. Each file is checked against its
//! published checksum before it is used.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager};

use crate::catalog::{Entry, Kind};

#[derive(Serialize, Clone, Copy, Default, Debug)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
}

struct Job {
    progress: Progress,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct Downloads(
    Mutex<HashMap<&'static str, Job>>,
    /// The model last chosen, speech or not, so an earlier download cannot take its place.
    Mutex<HashMap<bool, &'static str>>,
);

impl Downloads {
    pub fn progress(&self, id: &str) -> Option<Progress> {
        self.0.lock().unwrap().get(id).map(|j| j.progress)
    }

    pub fn cancel(&self, id: &str) {
        if let Some(job) = self.0.lock().unwrap().get(id) {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn chose(&self, kind: Kind, id: &'static str) {
        self.1.lock().unwrap().insert(matches!(kind, Kind::Speech), id);
    }

    fn still_chosen(&self, kind: Kind, id: &str) -> bool {
        self.1.lock().unwrap().get(&matches!(kind, Kind::Speech)) == Some(&id)
    }

    fn set(&self, id: &'static str, progress: Progress) {
        if let Some(job) = self.0.lock().unwrap().get_mut(id) {
            job.progress = progress;
        }
    }
}

/// Starts a download unless one is already running for this model. When it
/// finishes, `select` makes it the model in use, unless another was chosen meanwhile.
pub fn start(app: &AppHandle, kind: Kind, entry: &'static Entry, select: bool) {
    let downloads = app.state::<Downloads>();
    if select {
        downloads.chose(kind, entry.id);
    }
    {
        let mut jobs = downloads.0.lock().unwrap();
        if jobs.contains_key(entry.id) {
            return;
        }
        jobs.insert(
            entry.id,
            Job { progress: Progress { done: 0, total: entry.bytes }, cancel: Arc::new(AtomicBool::new(false)) },
        );
    }
    let _ = app.emit("models", ());
    let app = app.clone();
    std::thread::spawn(move || {
        let downloads = app.state::<Downloads>();
        let cancel = downloads.0.lock().unwrap()[entry.id].cancel.clone();
        let dir = crate::models::dir(&app);
        let result = fetch(entry, &dir, &cancel, |progress| {
            downloads.set(entry.id, progress);
            let _ = app.emit("models", ());
        });
        downloads.0.lock().unwrap().remove(entry.id);
        match result {
            // Also a plain download that was chosen while it ran.
            Ok(()) if downloads.still_chosen(kind, entry.id) => crate::models::select(&app, kind, entry.id),
            Ok(()) => {}
            Err(e) if e == CANCELLED => {}
            Err(e) => crate::fail(&app, format!("{}: {e}", entry.name)),
        }
        let _ = app.emit("models", ());
    });
}

const CANCELLED: &str = "cancelled";

/// Downloads into `<file>.part`, picking up where an earlier try stopped.
pub fn fetch(entry: &Entry, dir: &Path, cancel: &AtomicBool, on_progress: impl Fn(Progress)) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let target = dir.join(entry.file);
    let part = dir.join(format!("{}.part", entry.file));
    let mut have = fs::metadata(&part).map_or(0, |m| m.len());

    let mut request = ureq::get(entry.url);
    if have > 0 {
        request = request.header("Range", format!("bytes={have}-"));
    }
    let mut response = match request.config().timeout_connect(Some(Duration::from_secs(20))).build().call() {
        Ok(response) => response,
        // Nothing left to fetch: an earlier try got everything but was not finished off.
        Err(ureq::Error::StatusCode(416)) if have > 0 => return finish(entry, &part, &target, hash_file(&part)?),
        Err(e) => return Err(format!("could not download ({e}). Check the internet connection and try again")),
    };
    let resumed = have > 0 && response.status().as_u16() == 206;
    if !resumed {
        have = 0;
    }
    let total = have + response.body().content_length().unwrap_or(entry.bytes.saturating_sub(have));

    let mut hasher = Sha256::new();
    let mut out = if resumed {
        hasher = hash_file(&part)?;
        OpenOptions::new().append(true).open(&part).map_err(|e| e.to_string())?
    } else {
        File::create(&part).map_err(|e| e.to_string())?
    };

    let mut reader = response.body_mut().with_config().limit(u64::MAX).reader();
    let mut buffer = vec![0u8; 256 * 1024];
    let mut done = have;
    let mut last = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(CANCELLED.into());
        }
        let n = reader.read(&mut buffer).map_err(|e| format!("the connection broke ({e}). Try again to carry on"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        out.write_all(&buffer[..n]).map_err(|e| format!("could not save the file ({e})"))?;
        done += n as u64;
        if last.elapsed() > Duration::from_millis(250) {
            on_progress(Progress { done, total });
            last = Instant::now();
        }
    }
    out.flush().map_err(|e| e.to_string())?;
    drop(out);

    finish(entry, &part, &target, hasher)
}

/// The hash of a file's bytes so far, to carry on from.
fn hash_file(path: &Path) -> Result<Sha256, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(hasher);
        }
        hasher.update(&buffer[..n]);
    }
}

/// Keeps the file only if it is exactly what was published.
fn finish(entry: &Entry, part: &Path, target: &Path, hasher: Sha256) -> Result<(), String> {
    if hex(&hasher.finalize()) != entry.sha256 {
        let _ = fs::remove_file(part);
        return Err("the download was damaged (checksum mismatch). Try again".into());
    }
    fs::rename(part, target).map_err(|e| e.to_string())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real download, stopped halfway and resumed. Needs the internet:
    /// VF_TEXT=qwen3.5-0.8b cargo test --release downloads_stops_and_resumes -- --ignored --nocapture
    #[test]
    #[ignore]
    fn downloads_stops_and_resumes() {
        let entry = crate::catalog::text(&std::env::var("VF_TEXT").unwrap_or_else(|_| "qwen3.5-0.8b".into()));
        let dir = std::env::temp_dir().join(format!("vf-download-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let cancel = AtomicBool::new(false);
        let started = Instant::now();
        let first = std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_secs(3));
                cancel.store(true, Ordering::Relaxed);
            });
            fetch(entry, &dir, &cancel, |p| println!("  {} of {} MB", p.done / 1_000_000, p.total / 1_000_000))
        });
        assert_eq!(first, Err(CANCELLED.to_string()));
        let partial = fs::metadata(dir.join(format!("{}.part", entry.file))).unwrap().len();
        println!("stopped after {:.0}s with {} MB", started.elapsed().as_secs_f32(), partial / 1_000_000);
        assert!(partial > 0 && partial < entry.bytes);

        cancel.store(false, Ordering::Relaxed);
        fetch(entry, &dir, &cancel, |_| {}).unwrap();
        let size = fs::metadata(dir.join(entry.file)).unwrap().len();
        println!("finished: {} MB, checksum ok, {:.0}s in all", size / 1_000_000, started.elapsed().as_secs_f32());
        assert!(!dir.join(format!("{}.part", entry.file)).exists());

        // A wrong checksum is refused and the file is thrown away.
        let bad = Entry { sha256: "0000000000000000000000000000000000000000000000000000000000000000", file: "bad.gguf", ..*entry };
        let _ = fs::copy(dir.join(entry.file), dir.join("bad.gguf.part"));
        assert!(fetch(&bad, &dir, &cancel, |_| {}).unwrap_err().contains("damaged"));
        assert!(!dir.join("bad.gguf").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
