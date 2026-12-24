//! Offline dictation. Only explicit capture opens an input device.
//! Keep the recognizer off the UI/audio threads and reuse it for consecutive clips.

use handy_recorder::{AudioChunk, CollectingSink, Recorder, RecorderConfig, Sink};
use std::path::Path;
use transcribe_cpp::{Feature, Model, RunOptions, Session};

pub const SAMPLE_RATE: u32 = 16_000;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Recorder(#[from] handy_recorder::Error),
    #[error("incomplete recording ({reason:?}, {dropped_frames} dropped frames)")]
    Incomplete {
        reason: handy_recorder::EndReason,
        dropped_frames: u64,
    },
    #[error("expected 16 kHz mono audio")]
    Format,
    #[error("empty or invalid PCM input")]
    InvalidSamples,
    #[error("this model does not support vocabulary hints")]
    UnsupportedVocabulary,
    #[error(transparent)]
    Inference(#[from] transcribe_cpp::Error),
}

/// Dropping an active capture discards it and closes the input device.
pub struct Capture(Recorder<SpeechSink>);

pub struct SpeechSink {
    audio: CollectingSink,
    meter: Option<Box<dyn FnMut(f32) + Send>>,
}

impl Sink for SpeechSink {
    fn process_chunk(&mut self, chunk: AudioChunk<'_>) {
        self.audio.process_chunk(chunk);
        if let Some(meter) = &mut self.meter {
            let samples = &chunk.samples[..chunk.valid_frames];
            let power = samples.iter().map(|s| s * s).sum::<f32>();
            meter((power / samples.len().max(1) as f32).sqrt());
        }
    }
}

impl Capture {
    pub fn start(
        on_failure: impl FnOnce(handy_recorder::Error) + Send + 'static,
    ) -> Result<Self, Error> {
        Self::open(
            Recorder::open_with_failure_handler(RecorderConfig::speech(), on_failure)?,
            None,
        )
    }

    /// Reports mono RMS on the delivery thread. The callback must not block.
    pub fn start_metered(
        on_failure: impl FnOnce(handy_recorder::Error) + Send + 'static,
        meter: impl FnMut(f32) + Send + 'static,
    ) -> Result<Self, Error> {
        Self::open(
            Recorder::open_with_failure_handler(RecorderConfig::speech(), on_failure)?,
            Some(Box::new(meter)),
        )
    }

    /// Also accepts a recorder opened on a selected input device.
    pub fn from_recorder(recorder: Recorder<SpeechSink>) -> Result<Self, Error> {
        Self::open(recorder, None)
    }

    fn open(
        recorder: Recorder<SpeechSink>,
        meter: Option<Box<dyn FnMut(f32) + Send>>,
    ) -> Result<Self, Error> {
        let format = recorder.info().format;
        if format.sample_rate != SAMPLE_RATE || format.channels != 1 {
            return Err(Error::Format);
        }
        recorder
            .start(SpeechSink {
                audio: CollectingSink::new(),
                meter,
            })
            .map_err(|err| err.error)?;
        Ok(Self(recorder))
    }

    /// Avoid submitting a truncated utterance as a complete instruction.
    pub fn finish(self) -> Result<Vec<f32>, Error> {
        let stopped = self.0.stop()?;
        if !stopped.is_complete() {
            return Err(Error::Incomplete {
                reason: stopped.end_reason,
                dropped_frames: stopped.dropped_frames,
            });
        }
        self.0.close()?;
        Ok(stopped.sink.audio.into_samples())
    }
}

/// One term or phrase per line. Preserve priority, case and internal spaces.
pub fn vocabulary(lines: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    lines
        .lines()
        .map(str::trim)
        .filter(|term| !term.is_empty() && seen.insert(*term))
        .map(str::to_owned)
        .collect()
}

pub struct Recognizer {
    session: Session,
    model: Model,
}

impl Recognizer {
    pub fn load(path: impl AsRef<Path>) -> Result<Self, Error> {
        let model = Model::load(path)?;
        if model.capabilities()?.native_sample_rate != SAMPLE_RATE as i32 {
            return Err(Error::Format);
        }
        let session = model.session()?;
        Ok(Self { model, session })
    }

    pub fn backend(&self) -> String {
        self.model.backend()
    }

    /// Raw model output for one 16 kHz mono clip. No rewriting or automatic actions.
    pub fn transcribe(&mut self, pcm: &[f32], words: &[String]) -> Result<String, Error> {
        if pcm.is_empty() || !pcm.iter().all(|s| s.is_finite()) {
            return Err(Error::InvalidSamples);
        }
        if !words.is_empty() && !self.model.supports(Feature::Vocabulary) {
            return Err(Error::UnsupportedVocabulary);
        }
        let options = RunOptions {
            vocabulary: words.to_vec(),
            ..Default::default()
        };
        Ok(self.session.run(pcm, &options)?.text)
    }
}

#[cfg(test)]
mod tests;
