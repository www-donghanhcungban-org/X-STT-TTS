//! Models that run on Sherpa-ONNX: voice detection, Whisper, VAIS and Kokoro.

use std::ffi::{CStr, CString, c_char};
use std::path::Path;
use std::ptr::NonNull;

use serde::Deserialize;
use sherpa_onnx::{
    GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig, OfflineTtsModelConfig,
    OfflineTtsVitsModelConfig, SileroVadModelConfig, VadModelConfig, VoiceActivityDetector,
};
use sherpa_onnx_sys as sys;

use crate::audio::RATE;
use crate::engine::{Detector, Language, Recognizer, Synthesizer};
use crate::error::{Error, Result};
use crate::models;

const WINDOW: usize = 512;
const EDGE: usize = RATE / 10;

/// The path of an installed file. Sherpa ends the whole process when a file is missing, so look first.
fn path(root: &Path, name: &str) -> Result<String> {
    let item = root.join(name);
    if !item.exists() {
        return Err(Error::Failed("A model file is missing. Run xspeech models"));
    }
    item.into_os_string().into_string().map_err(|_| Error::Failed("SPEECH_MODELS must be a UTF-8 path"))
}

/// Splits recordings into regions with speech.
pub struct Vad(VoiceActivityDetector);

impl Vad {
    pub fn open(root: &Path) -> Result<Self> {
        let config = VadModelConfig {
            silero_vad: SileroVadModelConfig {
                model: Some(path(root, models::VAD)?),
                threshold: 0.5,
                min_speech_duration: 0.12,
                min_silence_duration: 0.5,
                max_speech_duration: 22.0,
                window_size: WINDOW as i32,
            },
            sample_rate: RATE as i32,
            num_threads: 1,
            ..Default::default()
        };
        let detector = VoiceActivityDetector::create(&config, 30.0);
        detector.map(Self).ok_or(Error::Failed("Invalid voice detector"))
    }
}

/// Pad the edges of a region without repeating words of the one before, which ended at `last`.
fn padded(last: &mut usize, begin: usize, length: usize, total: usize) -> Option<(usize, usize)> {
    let start = (*last).max(begin.saturating_sub(EDGE));
    *last = total.min(begin + length + EDGE);
    (*last > start).then_some((start, *last))
}

impl Detector for Vad {
    fn regions(&mut self, samples: &[f32]) -> Vec<(usize, usize)> {
        let vad = &self.0;
        vad.reset();
        let mut last = 0;
        let mut found = Vec::new();
        let count = samples.len().div_ceil(WINDOW);
        for (i, frame) in samples.chunks(WINDOW).enumerate() {
            if frame.len() < WINDOW {
                let mut full = [0.0; WINDOW];
                full[..frame.len()].copy_from_slice(frame);
                vad.accept_waveform(&full);
            } else {
                vad.accept_waveform(frame);
            }
            if i + 1 == count {
                vad.flush();
            }
            while let Some(region) = vad.front() {
                let begin = region.start().max(0) as usize;
                let length = region.samples().len();
                vad.pop();
                found.extend(padded(&mut last, begin, length, samples.len()));
            }
        }
        found
    }
}

unsafe extern "C" {
    // Part of the C API, but not of the sherpa-onnx-sys bindings.
    fn SherpaOnnxOfflineRecognizerSetConfig(
        recognizer: *const sys::OfflineRecognizer,
        config: *const sys::OfflineRecognizerConfig,
    );
}

/// Whisper with a language per request. The safe wrapper fixes the language when the model loads.
pub struct Whisper {
    recognizer: NonNull<sys::OfflineRecognizer>,
    files: WhisperFiles,
}

struct WhisperFiles {
    encoder: CString,
    decoder: CString,
    tokens: CString,
    threads: i32,
}

// SAFETY: the C++ recognizer has no thread affinity, and `&mut self` allows one call at a time.
unsafe impl Send for Whisper {}

#[derive(Deserialize)]
struct Heard {
    text: String,
    #[serde(default)]
    lang: String,
}

impl WhisperFiles {
    fn with_config<T>(
        &self,
        language: &CStr,
        call: impl FnOnce(*const sys::OfflineRecognizerConfig) -> T,
    ) -> T {
        // SAFETY: the C structure holds only numbers and pointers. The C API reads zero as "use the default".
        let mut config: sys::OfflineRecognizerConfig = unsafe { std::mem::zeroed() };
        config.feat_config.sample_rate = RATE as i32;
        config.feat_config.feature_dim = 80;
        config.model_config.whisper.encoder = self.encoder.as_ptr();
        config.model_config.whisper.decoder = self.decoder.as_ptr();
        config.model_config.whisper.language = language.as_ptr();
        config.model_config.whisper.task = c"transcribe".as_ptr();
        config.model_config.whisper.tail_paddings = -1;
        config.model_config.tokens = self.tokens.as_ptr();
        config.model_config.num_threads = self.threads;
        config.decoding_method = c"greedy_search".as_ptr();
        call(&config)
    }
}

impl Whisper {
    pub fn open(root: &Path, threads: usize) -> Result<Self> {
        let text = |name| {
            let path = CString::new(path(root, name)?);
            path.or(Err(Error::Failed("SPEECH_MODELS must not contain NUL")))
        };
        let files = WhisperFiles {
            encoder: text("turbo-encoder.int8.onnx")?,
            decoder: text("turbo-decoder.int8.onnx")?,
            tokens: text("turbo-tokens.txt")?,
            threads: threads as i32,
        };
        // SAFETY: every string in the configuration outlives the call, which copies them.
        let created =
            files.with_config(c"", |config| unsafe { sys::SherpaOnnxCreateOfflineRecognizer(config) });
        let recognizer = NonNull::new(created.cast_mut()).ok_or(Error::Failed("Invalid Whisper model"))?;
        Ok(Self { recognizer, files })
    }
}

impl Recognizer for Whisper {
    /// Always sets the language, so that a forced one never stays for the next recording.
    fn prepare(&mut self, language: Language) {
        let code = match language {
            Language::Auto => c"",
            Language::Vi => c"vi",
            Language::En => c"en",
        };
        // SAFETY: the recognizer is valid until drop, and the configuration outlives the call.
        self.files.with_config(code, |config| unsafe {
            SherpaOnnxOfflineRecognizerSetConfig(self.recognizer.as_ptr(), config);
        });
    }

    fn hear(&mut self, region: &[f32], _: Language) -> Result<(String, String)> {
        // Preserve the last syllable when the recording ends mid-frame.
        let mut padded = region.to_vec();
        padded.resize(region.len() + RATE / 2, 0.0);
        // SAFETY: pointers come from the matching constructors, are checked, and are freed once.
        let json = unsafe {
            let stream = sys::SherpaOnnxCreateOfflineStream(self.recognizer.as_ptr()).as_ref();
            let stream: *const _ = stream.ok_or(Error::Failed("Whisper did not create a stream"))?;
            sys::SherpaOnnxAcceptWaveformOffline(stream, RATE as i32, padded.as_ptr(), padded.len() as i32);
            sys::SherpaOnnxDecodeOfflineStream(self.recognizer.as_ptr(), stream);
            let result: *const c_char = sys::SherpaOnnxGetOfflineStreamResultAsJson(stream);
            let copy = (!result.is_null()).then(|| CStr::from_ptr(result).to_string_lossy().into_owned());
            sys::SherpaOnnxDestroyOfflineStreamResultJson(result);
            sys::SherpaOnnxDestroyOfflineStream(stream);
            copy
        };
        let heard: Heard = json
            .and_then(|text| serde_json::from_str(&text).ok())
            .ok_or(Error::Failed("Whisper returned no result"))?;
        let language = heard.lang.trim_matches(['<', '|', '>']).to_owned();
        Ok((heard.text.trim().to_owned(), language))
    }
}

impl Drop for Whisper {
    fn drop(&mut self) {
        // SAFETY: created by `open`, and nothing uses it after this.
        unsafe { sys::SherpaOnnxDestroyOfflineRecognizer(self.recognizer.as_ptr()) }
    }
}

/// A synthesizer with one or more built-in speakers.
pub struct Tts(OfflineTts);

impl Tts {
    pub fn vietnamese(root: &Path, threads: usize) -> Result<Self> {
        let folder = root.join(models::VI);
        Self::create(&OfflineTtsConfig {
            model: OfflineTtsModelConfig {
                vits: OfflineTtsVitsModelConfig {
                    model: Some(path(&folder, "vi_VN-vais1000_low.onnx")?),
                    tokens: Some(path(&folder, "tokens.txt")?),
                    data_dir: Some(path(&folder, "espeak-ng-data")?),
                    ..Default::default()
                },
                num_threads: threads as i32,
                ..Default::default()
            },
            rule_fsts: Some(path(&root.join(models::TN), "vietnamese_tn.fst")?),
            ..Default::default()
        })
    }

    pub fn english(root: &Path, threads: usize) -> Result<Self> {
        let folder = root.join(models::EN);
        Self::create(&OfflineTtsConfig {
            model: OfflineTtsModelConfig {
                kokoro: OfflineTtsKokoroModelConfig {
                    model: Some(path(&folder, "model.int8.onnx")?),
                    voices: Some(path(&folder, "voices.bin")?),
                    tokens: Some(path(&folder, "tokens.txt")?),
                    data_dir: Some(path(&folder, "espeak-ng-data")?),
                    lexicon: Some(path(&folder, "lexicon-us-en.txt")?),
                    ..Default::default()
                },
                num_threads: threads as i32,
                ..Default::default()
            },
            ..Default::default()
        })
    }

    fn create(config: &OfflineTtsConfig) -> Result<Self> {
        OfflineTts::create(config).map(Self).ok_or(Error::Failed("Invalid TTS model"))
    }
}

impl Synthesizer for Tts {
    fn rate(&self) -> usize {
        self.0.sample_rate() as usize
    }

    fn say(&mut self, piece: &str, speaker: i32, speed: f64) -> Result<Vec<f32>> {
        let config = GenerationConfig { sid: speaker, speed: speed as f32, ..Default::default() };
        let made = self.0.generate_with_config::<fn(&[f32], f32) -> bool>(piece, &config, None);
        Ok(made.ok_or(Error::Failed("Synthesis failed"))?.samples().to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_paths_must_exist_and_be_text() {
        use std::os::unix::ffi::OsStrExt;
        let folder = tempfile::tempdir().unwrap();
        assert!(path(folder.path(), "a").unwrap_err().to_string().contains("xspeech models"));
        let odd = folder.path().join(std::ffi::OsStr::from_bytes(b"\xff"));
        std::fs::create_dir(&odd).unwrap();
        assert_eq!(path(&odd, "."), Err(Error::Failed("SPEECH_MODELS must be a UTF-8 path")));
    }

    #[test]
    fn partial_installations_are_refused_before_entering_sherpa() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let missing = Some(Error::Failed("A model file is missing. Run xspeech models"));
        assert_eq!(Vad::open(root).err(), missing);
        for name in ["turbo-encoder.int8.onnx", "turbo-decoder.int8.onnx", "turbo-tokens.txt"] {
            assert_eq!(Whisper::open(root, 1).err(), missing);
            std::fs::write(root.join(name), []).unwrap();
        }
        for (folder, files, open) in [
            (
                models::VI,
                &["vi_VN-vais1000_low.onnx", "tokens.txt", "espeak-ng-data"][..],
                Tts::vietnamese as fn(&Path, usize) -> Result<Tts>,
            ),
            (
                models::EN,
                &["model.int8.onnx", "voices.bin", "tokens.txt", "espeak-ng-data", "lexicon-us-en.txt"][..],
                Tts::english,
            ),
        ] {
            let path = root.join(folder);
            std::fs::create_dir(&path).unwrap();
            for name in files {
                assert_eq!(open(root, 1).err(), missing);
                std::fs::write(path.join(name), []).unwrap();
            }
        }
        assert_eq!(Tts::vietnamese(root, 1).err(), missing, "missing normalization rules");
    }

    #[test]
    fn padded_regions_do_not_overlap() {
        let mut last = 0;
        assert_eq!(padded(&mut last, 0, 1000, 6001), Some((0, 2600)));
        assert_eq!(padded(&mut last, 5000, 1000, 6001), Some((3400, 6001)));
        assert_eq!(padded(&mut last, 5000, 1000, 6001), None);
        last = 4000;
        assert_eq!(padded(&mut last, 5000, 100, 9000), Some((4000, 6700)));
    }
}
