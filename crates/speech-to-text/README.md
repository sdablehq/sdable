# Offline speech to text

The current Sdable dictation baseline uses handy-recorder 0.1.2, transcribe-cpp 0.6.0 and the Qwen3-ASR 0.6B Q8_0 model pinned below. The model stays external to the desktop bundle.

`Capture` uses [handy-recorder](https://crates.io/crates/handy-recorder) to collect 16 kHz mono speech. Only `Capture::start` opens the default device. `finish` rejects incomplete recordings. Dropping a capture cancels it.

`Recognizer` loads a local GGUF with [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp). Keep one instance on a worker thread for sequential clips. Apple Silicon builds use Metal. Other targets use the CPU backend. The library returns raw text. The caller owns storage, user edits and submission.

## Compare vocabulary hints

From the workspace root, pass a model, a UTF-8 file with one term or phrase per line and one or more 16-bit PCM WAV files.

```sh
cargo run --locked --release -p speech-to-text --example compare -- model.gguf terms.txt clip.wav
```

The example uses a simulated input device and requires no microphone. Each WAV passes through the recorder once. Both runs receive the same samples in alternating order across files. Each JSON line contains `file`, `rate`, `samples` and two results, `plain` and `hinted`, each with `text` and elapsed `ms`. Model loading and replay time are excluded. Logs go to stderr.

The comparison uses [Qwen3-ASR 0.6B Q8_0](https://huggingface.co/handy-computer/Qwen3-ASR-0.6B-gguf/resolve/e4e16599b900eb0cb36e524514756bb92eb092b7/Qwen3-ASR-0.6B-Q8_0.gguf) from [Handy’s catalog](https://github.com/cjpais/Handy/blob/da0efb5e43273ce8bd5901362079726b9843d62d/src-tauri/src/catalog/catalog.json#L680-L739). The model is an external input, never downloaded by this crate. Verify its SHA-256 before loading.

```text
f081b2d5e23bd669d92cc331d722a8a0681943b8e6f34b48996fd5c319b5acd8
```

Keep clips short when comparing results. No voice activity detection, language forcing, automatic segmentation or transcript corrections are applied. Test out-of-vocabulary speech and negations alongside expected terms. A model can insert unspoken hints or omit words.

```sh
cargo test --locked --release -p speech-to-text --all-targets
```
