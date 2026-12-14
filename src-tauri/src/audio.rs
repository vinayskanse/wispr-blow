//! Microphone capture. The mic is open only between `start` and `stop`.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, Weak};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};

const TARGET_RATE: u32 = 16_000;

pub struct Recording {
    stream: cpal::Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    rate: u32,
    level: Arc<AtomicU32>,
}

pub fn start() -> Result<Recording, String> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("No microphone found")?;
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    open(&device, &config)
}

/// Records what the Mac is playing (a video, a call), not the microphone. macOS asks
/// for permission the first time, and until it is given the audio is silence.
pub fn start_system() -> Result<Recording, String> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("No sound output found")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    // An output device is recorded through a "tap" on what it plays.
    open(&device, &config)
}

fn open(device: &cpal::Device, config: &cpal::SupportedStreamConfig) -> Result<Recording, String> {
    let samples = Arc::new(Mutex::new(Vec::new()));
    let level = Arc::new(AtomicU32::new(0));
    let stream = match config.sample_format() {
        SampleFormat::F32 => build::<f32>(device, config, samples.clone(), level.clone()),
        SampleFormat::I16 => build::<i16>(device, config, samples.clone(), level.clone()),
        SampleFormat::I32 => build::<i32>(device, config, samples.clone(), level.clone()),
        other => Err(format!("Unsupported microphone format: {other}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(Recording { stream, samples, rate: config.sample_rate(), level })
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::SupportedStreamConfig,
    samples: Arc<Mutex<Vec<f32>>>,
    level: Arc<AtomicU32>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels() as usize;
    device
        .build_input_stream(
            config.config(),
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                let mut out = samples.lock().unwrap();
                // Average the channels down to mono.
                let start = out.len();
                out.extend(data.chunks(channels).map(|frame| {
                    frame.iter().map(|&s| f32::from_sample(s)).sum::<f32>() / channels as f32
                }));
                level.store(loudness(&out[start..]).to_bits(), Ordering::Relaxed);
            },
            |e| eprintln!("microphone error: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}

/// How loud a piece of audio is, from 0 to 1, for the bar's waveform.
fn loudness(samples: &[f32]) -> f32 {
    let square = samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32;
    // Speech sits low in the raw range, so spread out the quiet end.
    (square.sqrt() * 8.0).sqrt().min(1.0)
}

/// The latest loudness, readable until the recording is dropped.
pub struct Level(Weak<AtomicU32>);

impl Level {
    pub fn get(&self) -> Option<f32> {
        self.0.upgrade().map(|l| f32::from_bits(l.load(Ordering::Relaxed)))
    }
}

impl Recording {
    pub fn level(&self) -> Level {
        Level(Arc::downgrade(&self.level))
    }

    /// Takes the audio heard since the last call, as mono 16 kHz, and keeps recording.
    pub fn drain(&self) -> Vec<f32> {
        let taken = std::mem::take(&mut *self.samples.lock().unwrap());
        resample(&taken, self.rate, TARGET_RATE)
    }

    /// Closes the mic and returns mono 16 kHz audio.
    pub fn stop(self) -> Vec<f32> {
        drop(self.stream);
        let samples = self.samples.lock().unwrap();
        resample(&samples, self.rate, TARGET_RATE)
    }
}

/// Averages each window of input samples, which also filters out most aliasing.
fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let step = from as f64 / to as f64;
    let len = (input.len() as f64 / step) as usize;
    (0..len)
        .map(|i| {
            let start = (i as f64 * step) as usize;
            let end = (((i + 1) as f64 * step) as usize).clamp(start + 1, input.len());
            input[start..end].iter().sum::<f32>() / (end - start) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loudness_stays_between_silence_and_full() {
        assert_eq!(loudness(&[0.0; 100]), 0.0);
        assert_eq!(loudness(&[1.0; 100]), 1.0);
        assert!(loudness(&[0.02; 100]) > 0.3, "quiet speech still moves the bars");
    }

    #[test]
    fn resamples_48k_to_16k() {
        let out = resample(&vec![0.5; 48_000], 48_000, 16_000);
        assert_eq!(out.len(), 16_000);
        assert!(out.iter().all(|&s| (s - 0.5).abs() < 1e-6));
    }

    #[test]
    fn resamples_44k1_to_16k() {
        assert_eq!(resample(&vec![0.0; 44_100], 44_100, 16_000).len(), 16_000);
    }
}
