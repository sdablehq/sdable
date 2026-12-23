//! Feed each WAV through handy-recorder once, then compare the exact same
//! samples with and without vocabulary. The fake device never opens a mic.
use handy_recorder::{RecorderConfig, testing::FakeMic};
use serde_json::json;
use speech_to_text::{Capture, Recognizer, SAMPLE_RATE, vocabulary};
use std::path::Path;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn replay(mut wav: hound::WavReader<impl std::io::Read>) -> Result<Vec<f32>> {
    let spec = wav.spec();
    if spec.sample_format != hound::SampleFormat::Int || spec.bits_per_sample != 16 {
        return Err("expected a 16-bit PCM WAV".into());
    }
    let mic = FakeMic::new(spec.sample_rate, spec.channels);
    let recorder = mic.open(RecorderConfig::speech(), None, Duration::from_secs(5))?;
    let capture = Capture::from_recorder(recorder)?;
    let frames = (spec.sample_rate / 50).max(1) as usize;
    let mut samples = wav.samples::<i16>();
    loop {
        let block = samples
            .by_ref()
            .take(frames * spec.channels as usize)
            .map(|s| s.map(|v| f32::from(v) / 32768.0))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if block.is_empty() {
            break;
        }
        if !mic.push(&block) {
            return Err("replay stream closed".into());
        }
        // Let the recorder drain its bounded device ring during accelerated playback.
        std::thread::sleep(Duration::from_millis(1));
    }
    // The physical device normally keeps delivering callbacks during stop.
    // A zero-frame block acknowledges that boundary without padding the clip.
    #[expect(
        clippy::disallowed_methods,
        reason = "The fake device needs callbacks during stop. This example joins its only helper before inference."
    )]
    let stop = std::thread::spawn(move || capture.finish());
    while !stop.is_finished() && mic.push(&[]) {
        std::thread::sleep(Duration::from_millis(1));
    }
    Ok(stop.join().map_err(|_| "replay stop failed")??)
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let usage = "usage: compare MODEL.gguf TERMS.txt CLIP.wav ...";
    let model = args.next().ok_or(usage)?;
    let words = vocabulary(&std::fs::read_to_string(args.next().ok_or(usage)?)?);
    if words.is_empty() || args.len() == 0 {
        return Err(usage.into());
    }
    let start = Instant::now();
    let mut asr = Recognizer::load(model)?;
    eprintln!(
        "Backend {}. Loaded in {:?}. {} terms.",
        asr.backend(),
        start.elapsed(),
        words.len()
    );

    for (i, path) in args.enumerate() {
        let path = Path::new(&path);
        let pcm = replay(hound::WavReader::open(path)?)?;
        let mut row = json!({"file": path.file_name().and_then(|name| name.to_str()),
            "samples": pcm.len(), "rate": SAMPLE_RATE});
        // Alternate order so initial warmup / thermal effects don't all favor one condition.
        for enabled in [i % 2 == 1, i % 2 == 0] {
            let start = Instant::now();
            let text = asr.transcribe(&pcm, if enabled { &words } else { &[] })?;
            row[if enabled { "hinted" } else { "plain" }] =
                json!({"text": text, "ms": start.elapsed().as_secs_f64() * 1000.0});
        }
        println!("{row}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn replay_delivers_the_exact_mono_samples_without_padding() -> Result<()> {
        let mut bytes = Cursor::new(Vec::new());
        let mut w = hound::WavWriter::new(
            &mut bytes,
            hound::WavSpec {
                channels: 1,
                sample_rate: SAMPLE_RATE,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        for value in [0i16, -32768, 16384, 8192] {
            w.write_sample(value)?;
        }
        w.finalize()?;
        bytes.set_position(0);
        let audio = replay(hound::WavReader::new(bytes)?)?;
        assert_eq!(audio, [0.0, -1.0, 0.5, 0.25]);
        Ok(())
    }
}
