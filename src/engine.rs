//! The speech pipeline: which models a profile loads, and which one serves a call.

use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::audio::{self, Format, RATE};
use crate::compact::{DongLao, TinyAsr, cues, louder};
use crate::config::{Profile, Settings};
use crate::error::{Error, Result};
use crate::models;
use crate::sherpa::{Tts, Vad, Whisper};
use crate::vieneu::{self, VieNeu};

const KOKORO: [(&str, i32); 4] = [("af_heart", 3), ("am_michael", 16), ("bf_emma", 21), ("bm_george", 26)];
const VAIS: &str = "vi-vais";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Vi,
    En,
    #[default]
    Auto,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::Vi => "vi",
            Self::En => "en",
            Self::Auto => "auto",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Segment {
    pub id: usize,
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TimedWord {
    pub word: String,
    pub start: f64,
    pub end: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Transcript {
    pub text: String,
    pub language: String,
    pub duration: f64,
    pub segments: Vec<Segment>,
    /// Only TinyASR reports word times. Other models leave the list empty.
    pub words: Vec<TimedWord>,
}

/// What the HTTP layer needs from the models. Calls block.
pub trait Speech: Send + Sync + 'static {
    fn stt_models(&self) -> &[&'static str];
    fn voices(&self) -> &[String];
    fn speak(&self, text: &str, voice: &str, format: Format, speed: f64) -> Result<Vec<u8>>;
    fn identify(&self, data: &[u8]) -> Result<Language>;
    fn transcribe(&self, data: &[u8], language: Language, model: &str) -> Result<Transcript>;
}

/// Respect sentence boundaries and bound the native model's input length.
pub fn chunks(text: &str) -> Vec<String> {
    const WIDTH: usize = 200;
    let mut found = Vec::new();
    for line in text.lines() {
        let mut open = String::new();
        let mut length = 0;
        for word in line.split_whitespace() {
            let letters: Vec<char> = word.chars().collect();
            for part in letters.chunks(WIDTH) {
                if length + 1 + part.len() > WIDTH && length > 0 {
                    found.push(std::mem::take(&mut open));
                    length = 0;
                }
                if length > 0 {
                    open.push(' ');
                    length += 1;
                }
                open.extend(part);
                length += part.len();
            }
            if word.ends_with(['.', '!', '?', '…']) {
                found.push(std::mem::take(&mut open));
                length = 0;
            }
        }
        if !open.is_empty() {
            found.push(open);
        }
    }
    found
}

/// A panic inside a model leaves no broken state behind: every call resets what it uses.
fn lock<T>(model: &Mutex<T>) -> MutexGuard<'_, T> {
    model.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Finds the parts of a recording with speech, as sample offsets.
pub trait Detector: Send {
    fn regions(&mut self, samples: &[f32]) -> Vec<(usize, usize)>;
}

/// Hears one region at a time.
pub trait Recognizer: Send {
    /// Called once per recording, before its first region.
    fn prepare(&mut self, _: Language) {}
    /// Text and language code. The code can be empty when the model does not know.
    fn hear(&mut self, region: &[f32], language: Language) -> Result<(String, String)>;
}

/// Hears a whole recording and times every word. Several calls may run at the same time.
pub trait Listener: Send + Sync {
    fn detect(&self, samples: &[f32]) -> Language;
    fn words(&self, samples: &[f32], language: Language) -> Result<Vec<TimedWord>>;
}

/// Speaks a whole text. Returns 16-bit PCM and its sample rate. Several calls may run at the same time.
pub trait Narrator: Send + Sync {
    fn generate(&self, text: &str, voice: &str) -> Result<(Vec<u8>, usize)>;
}

/// Speaks one short piece at a time.
pub trait Synthesizer: Send {
    fn rate(&self) -> usize;
    fn say(&mut self, piece: &str, speaker: i32, speed: f64) -> Result<Vec<f32>>;
}

fn synthesize(model: &mut dyn Synthesizer, text: &str, speaker: i32, speed: f64) -> Result<(Vec<u8>, usize)> {
    let rate = model.rate();
    let mut pcm = Vec::new();
    for piece in chunks(text) {
        if !piece.chars().any(char::is_alphanumeric) {
            continue;
        }
        let samples = model.say(&piece, speaker, speed)?;
        if samples.is_empty() || !samples.iter().all(|s| s.is_finite()) {
            return Err(Error::Failed("Empty or invalid synthesis"));
        }
        if !pcm.is_empty() {
            // 120 ms between sentences.
            pcm.resize(pcm.len() + (rate * 12 + 50) / 100 * 2, 0);
        }
        pcm.extend(audio::pcm(&samples));
        if pcm.len() > 2 * rate * audio::MAX_SPEECH_SECONDS {
            return Err(Error::TooLong);
        }
    }
    Ok((pcm, rate))
}

type Shared<T> = Mutex<Box<T>>;

enum Voices {
    DongLao(Box<dyn Narrator>),
    Local { vi: Shared<dyn Synthesizer>, en: Option<Shared<dyn Synthesizer>> },
}

/// Locks keep each native model to one call at a time, whatever the HTTP layer admits.
/// TinyASR and DongLao need none: their weights are read-only and shared by parallel calls.
pub struct Engine {
    stt_models: Vec<&'static str>,
    voices: Vec<String>,
    tiny: Option<Box<dyn Listener>>,
    whisper: Option<Shared<dyn Recognizer>>,
    vad: Option<Shared<dyn Detector>>,
    tts: Voices,
    remote: Option<VieNeu>,
}

/// The product's own voices: a stable name in front of a DongLao voice.
const NAMED: [(&str, &str); 4] = [
    ("bao-an", "dl-dung-trung"),
    ("my-duyen", "dl-an-duyen"),
    ("anna", "dl-nora-grant"),
    ("joseph", "dl-ethan-vance"),
];

/// The voice behind a product name, or the name itself.
fn resolve(voice: &str) -> &str {
    NAMED.iter().find(|(name, _)| *name == voice).map_or(voice, |(_, real)| real)
}

/// The product names whose voice is installed, then every voice.
fn with_names(voices: &[String]) -> Vec<String> {
    let named = NAMED.iter().filter(|(_, real)| voices.iter().any(|voice| voice == real));
    named.map(|(name, _)| (*name).to_owned()).chain(voices.iter().cloned()).collect()
}

impl Engine {
    pub fn open(settings: &Settings) -> Result<Self> {
        let (root, threads) = (settings.models.as_path(), settings.threads);
        let remote = settings.vieneu.as_ref().map(|(url, key)| VieNeu::new(url, key)).transpose()?;
        let remote_voices = remote.iter().flat_map(|_| VieNeu::voices()).map(str::to_owned);
        let whisper_name =
            if settings.ct2_dir.is_some() { "whisper-local" } else { "whisper-large-v3-turbo" };
        let open_whisper = || -> Result<Shared<dyn Recognizer>> {
            if let Some(folder) = &settings.ct2_dir {
                return accelerated(folder, settings.cuda, threads);
            }
            Ok(Mutex::new(Box::new(Whisper::open(&root.join(models::WHISPER), threads)?)))
        };
        if settings.profile == Profile::Compact {
            let tiny = TinyAsr::open(root, threads)?;
            let mut donglao = DongLao::open(root, threads)?;
            if let Some(path) = &settings.pronunciations {
                donglao.load_pronunciations(path)?;
            }
            let mut engine = Self {
                stt_models: vec!["tinyasr"],
                voices: with_names(donglao.voices()).into_iter().chain(remote_voices).collect(),
                tiny: Some(Box::new(tiny)),
                whisper: None,
                vad: None,
                tts: Voices::DongLao(Box::new(donglao)),
                remote,
            };
            if settings.whisper_for_english {
                engine.whisper = Some(open_whisper()?);
                engine.vad = Some(Mutex::new(Box::new(Vad::open(root)?)));
                engine.stt_models.push(whisper_name);
            }
            return Ok(engine);
        }
        let bilingual = settings.profile == Profile::Bilingual;
        let mut stt_models = Vec::new();
        let whisper = if bilingual {
            stt_models.push(whisper_name);
            Some(open_whisper()?)
        } else {
            None
        };
        let mut tiny: Option<Box<dyn Listener>> = None;
        let mut vad: Option<Shared<dyn Detector>> = None;
        if bilingual {
            vad = Some(Mutex::new(Box::new(Vad::open(root)?)));
        } else {
            stt_models.push("tinyasr");
            tiny = Some(Box::new(TinyAsr::open(root, threads)?));
        }
        let mut en: Option<Shared<dyn Synthesizer>> = None;
        if bilingual {
            en = Some(Mutex::new(Box::new(Tts::english(root, threads)?)));
        }
        let english = KOKORO.iter().filter(|_| bilingual).map(|(name, _)| (*name).to_owned());
        Ok(Self {
            stt_models,
            voices: [VAIS.to_owned()].into_iter().chain(english).chain(remote_voices).collect(),
            tiny,
            whisper,
            vad,
            tts: Voices::Local { vi: Mutex::new(Box::new(Tts::vietnamese(root, threads)?)), en },
            remote,
        })
    }

    fn by_regions(
        &self,
        model: &Shared<dyn Recognizer>,
        samples: &[f32],
        language: Language,
    ) -> Result<Transcript> {
        let vad = self.vad.as_ref().ok_or(Error::Failed("Voice detector disabled"))?;
        let regions = lock(vad).regions(samples);
        let mut model = lock(model);
        model.prepare(language);
        let mut segments = Vec::new();
        let mut detected = BTreeSet::new();
        for (start, end) in regions {
            let (text, code) = model.hear(&samples[start..end], language)?;
            if text.is_empty() {
                continue;
            }
            if !code.is_empty() {
                detected.insert(code);
            }
            let seconds = |at: usize| at as f64 / RATE as f64;
            segments.push(Segment { id: segments.len(), start: seconds(start), end: seconds(end), text });
        }
        let language = if language != Language::Auto || detected.is_empty() {
            language.code().to_owned()
        } else {
            detected.into_iter().collect::<Vec<_>>().join(",")
        };
        let texts: Vec<_> = segments.iter().map(|segment| segment.text.as_str()).collect();
        Ok(Transcript {
            text: texts.join(" "),
            language,
            duration: samples.len() as f64 / RATE as f64,
            segments,
            words: Vec::new(),
        })
    }
}

#[cfg(feature = "accelerated")]
fn accelerated(folder: &std::path::Path, cuda: bool, threads: usize) -> Result<Shared<dyn Recognizer>> {
    Ok(Mutex::new(Box::new(crate::ct2::Ct2::open(folder, cuda, threads)?)))
}

#[cfg(not(feature = "accelerated"))]
fn accelerated(_: &std::path::Path, _: bool, _: usize) -> Result<Shared<dyn Recognizer>> {
    Err(Error::Failed("SPEECH_CT2_DIR needs a build with --features accelerated, or cuda for a GPU"))
}

impl Speech for Engine {
    fn stt_models(&self) -> &[&'static str] {
        &self.stt_models
    }

    fn voices(&self) -> &[String] {
        &self.voices
    }

    fn speak(&self, text: &str, voice: &str, format: Format, speed: f64) -> Result<Vec<u8>> {
        if let Some(remote) = &self.remote
            && VieNeu::voices().any(|name| name == voice)
        {
            return audio::encode(remote.generate(text, voice)?, vieneu::RATE, format, speed);
        }
        match &self.tts {
            Voices::DongLao(donglao) => {
                let (pcm, rate) = donglao.generate(text, resolve(voice))?;
                audio::encode(pcm, rate, format, speed)
            }
            Voices::Local { vi, en } => {
                let speaker = KOKORO.iter().find(|(name, _)| *name == voice).map(|(_, id)| *id);
                let (model, speaker) = match (speaker, en) {
                    (None, _) if voice == VAIS => (vi, 0),
                    (Some(id), Some(en)) => (en, id),
                    _ => return Err(Error::Failed("Voice disabled")),
                };
                // These models change the speed by themselves.
                let (pcm, rate) = synthesize(lock(model).as_mut(), text, speaker, speed)?;
                audio::encode(pcm, rate, format, 1.0)
            }
        }
    }

    fn identify(&self, data: &[u8]) -> Result<Language> {
        let tiny = self.tiny.as_ref().ok_or(Error::Failed("Language detection is disabled"))?;
        let samples = louder(audio::decode(data)?);
        Ok(tiny.detect(&samples))
    }

    fn transcribe(&self, data: &[u8], language: Language, model: &str) -> Result<Transcript> {
        let samples = audio::decode(data)?;
        match (model, &self.tiny, &self.whisper) {
            ("tinyasr", Some(tiny), _) => {
                let samples = louder(samples);
                let spoken = if language == Language::Auto { tiny.detect(&samples) } else { language };
                let words = tiny.words(&samples, spoken)?;
                let duration = samples.len() as f64 / RATE as f64;
                let texts: Vec<_> = words.iter().map(|word| word.word.as_str()).collect();
                Ok(Transcript {
                    text: texts.join(" "),
                    language: spoken.code().to_owned(),
                    duration,
                    segments: cues(&words, duration),
                    words,
                })
            }
            ("whisper-1" | "whisper-large-v3-turbo" | "whisper-local", _, Some(whisper)) => {
                self.by_regions(whisper, &louder(samples), language)
            }
            _ => Err(Error::Failed("Model disabled")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_keep_sentences_and_a_length_limit() {
        let text = "Một câu.  Câu hai!\nDòng mới không dấu\n\n…";
        assert_eq!(chunks(text), ["Một câu.", "Câu hai!", "Dòng mới không dấu", "…"]);
        assert_eq!(chunks("Giá 3.5 đô, v.v... thôi"), ["Giá 3.5 đô, v.v...", "thôi"]);
        let long = "tiếng ".repeat(100);
        let parts = chunks(&long);
        assert!(parts.iter().all(|part| part.chars().count() <= 200));
        assert_eq!(parts.join(" "), long.trim());
        let word = "ă".repeat(450);
        let lengths: Vec<_> = chunks(&word).iter().map(|part| part.chars().count()).collect();
        assert_eq!(lengths, [200, 200, 50]);
        assert!(chunks(" \n ").is_empty());
    }

    #[test]
    fn a_missing_model_stops_the_start() {
        let empty = tempfile::tempdir().unwrap();
        let root = empty.path().to_str().unwrap();
        let open = |extra: &[(&str, &str)]| {
            let all = [("SPEECH_MODELS", root)].into_iter().chain(extra.iter().copied());
            Engine::open(&Settings::load(all).unwrap()).err().unwrap().to_string()
        };
        assert!(open(&[]).contains("xspeech models"));
        assert!(open(&[("SPEECH_PROFILE", "bilingual")]).contains("xspeech models"));
        assert!(open(&[("SPEECH_PROFILE", "vi-cpu")]).contains("xspeech models"));
        assert!(open(&[("VIENEU_URL", "https://x?y"), ("VIENEU_API_KEY", "k")]).contains("VIENEU_URL"));
        let ct2 = open(&[("SPEECH_PROFILE", "bilingual"), ("SPEECH_CT2_DIR", root)]);
        #[cfg(not(feature = "accelerated"))]
        assert!(ct2.contains("--features accelerated"));
        #[cfg(feature = "accelerated")]
        assert!(ct2.contains("model.bin"));
    }

    /// Answers with fixed texts and remembers what it was given.
    struct Stub {
        log: std::sync::Arc<Mutex<Vec<String>>>,
        answers: Vec<(&'static str, &'static str)>,
    }

    impl Stub {
        fn note(&self, text: String) {
            self.log.lock().unwrap().push(text);
        }
    }

    impl Recognizer for Stub {
        fn prepare(&mut self, language: Language) {
            self.note(format!("prepare {}", language.code()));
        }

        fn hear(&mut self, region: &[f32], _: Language) -> Result<(String, String)> {
            self.note(format!("hear {}", region.len()));
            let (text, code) = self.answers.remove(0);
            Ok((text.into(), code.into()))
        }
    }

    impl Detector for Stub {
        fn regions(&mut self, samples: &[f32]) -> Vec<(usize, usize)> {
            let peak = samples.iter().fold(0.0_f32, |peak, s| peak.max(*s));
            self.note(format!("peak {peak:.1}"));
            vec![(0, 1600), (3200, 8000), (8000, 16000)]
        }
    }

    impl Listener for Stub {
        fn detect(&self, samples: &[f32]) -> Language {
            self.note(format!("detect {:.1}", samples[0]));
            Language::En
        }

        fn words(&self, _: &[f32], language: Language) -> Result<Vec<TimedWord>> {
            self.note(format!("words {}", language.code()));
            let word = |text: &str, start, end| TimedWord { word: text.into(), start, end };
            Ok(vec![word("Hello", 0.1, 0.3), word("there.", 0.4, 0.6)])
        }
    }

    impl Narrator for Stub {
        fn generate(&self, text: &str, voice: &str) -> Result<(Vec<u8>, usize)> {
            self.note(format!("{voice}: {text}"));
            Ok((vec![0; 4800], 24_000))
        }
    }

    /// 0.1 seconds for each piece, at a rate that tells the two voices apart.
    struct Tone(usize, f32);

    impl Synthesizer for Tone {
        fn rate(&self) -> usize {
            self.0
        }

        fn say(&mut self, piece: &str, speaker: i32, _: f64) -> Result<Vec<f32>> {
            assert!(!piece.is_empty() && speaker < 100);
            Ok(vec![self.1; if piece == "Rỗng." { 0 } else { self.0 / 10 }])
        }
    }

    type Log = std::sync::Arc<Mutex<Vec<String>>>;

    fn stub(log: &Log, answers: &[(&'static str, &'static str)]) -> Box<Stub> {
        Box::new(Stub { log: log.clone(), answers: answers.to_vec() })
    }

    fn local(log: &Log) -> Engine {
        let heard = [("Xin chào", "vi"), ("", "en"), ("hello", "en")];
        Engine {
            stt_models: vec!["whisper-large-v3-turbo"],
            voices: vec![VAIS.into(), "af_heart".into()],
            tiny: None,
            whisper: Some(Mutex::new(stub(log, &heard))),
            vad: Some(Mutex::new(stub(log, &[]))),
            tts: Voices::Local {
                vi: Mutex::new(Box::new(Tone(16_000, 0.1))),
                en: Some(Mutex::new(Box::new(Tone(24_000, 0.1)))),
            },
            remote: None,
        }
    }

    fn compact(log: &Log) -> Engine {
        Engine {
            stt_models: vec!["tinyasr"],
            voices: vec!["dl-x".into()],
            tiny: Some(stub(log, &[])),
            whisper: None,
            vad: None,
            tts: Voices::DongLao(stub(log, &[])),
            remote: Some(VieNeu::new("http://127.0.0.1:1", &crate::config::Secret::new("k")).unwrap()),
        }
    }

    /// One second at a quiet level, as a WAV file.
    fn quiet() -> Vec<u8> {
        audio::encode(audio::pcm(&[0.01; RATE]), RATE, Format::Wav, 1.0).unwrap()
    }

    fn taken(log: &Log) -> Vec<String> {
        std::mem::take(&mut log.lock().unwrap())
    }

    #[test]
    fn whisper_hears_raised_regions() {
        let log = Log::default();
        let engine = local(&log);
        let result = engine.transcribe(&quiet(), Language::Auto, "whisper-1").unwrap();
        assert_eq!(result.text, "Xin chào hello");
        // Every language found, in a stable order.
        assert_eq!((result.language.as_str(), result.duration), ("en,vi", 1.0));
        let times: Vec<_> = result.segments.iter().map(|s| (s.id, s.start, s.end)).collect();
        assert_eq!(times, [(0, 0.0, 0.1), (1, 0.5, 1.0)]);
        assert_eq!(taken(&log), ["peak 0.5", "prepare auto", "hear 1600", "hear 4800", "hear 8000"]);
    }

    #[test]
    fn whisper_keeps_text_without_language_codes() {
        let log = Log::default();
        let mut engine = local(&log);
        let heard = [("Xin", ""), ("", "en"), ("chào", "")];
        engine.whisper = Some(Mutex::new(stub(&log, &heard)));
        let result = engine.transcribe(&quiet(), Language::Auto, "whisper-1").unwrap();
        assert_eq!(result.text, "Xin chào");
        assert_eq!(result.language, "auto");
        assert_eq!(result.segments.len(), 2);
    }

    #[test]
    fn tinyasr_times_words_and_detects_the_language() {
        let log = Log::default();
        let engine = compact(&log);
        assert_eq!(engine.identify(&quiet()), Ok(Language::En));
        let result = engine.transcribe(&quiet(), Language::Auto, "tinyasr").unwrap();
        assert_eq!((result.text.as_str(), result.language.as_str()), ("Hello there.", "en"));
        assert_eq!((result.words.len(), result.segments.len()), (2, 1));
        engine.transcribe(&quiet(), Language::Vi, "tinyasr").unwrap();
        assert_eq!(taken(&log), ["detect 0.5", "detect 0.5", "words en", "words vi"]);
    }

    #[test]
    fn models_that_are_not_loaded_are_refused() {
        let log = Log::default();
        let (mut local, compact) = (local(&log), compact(&log));
        assert!(compact.transcribe(&quiet(), Language::Vi, "whisper-1").is_err());
        assert!(local.transcribe(&quiet(), Language::Vi, "tinyasr").is_err());
        assert!(local.identify(&quiet()).is_err());
        assert_eq!(local.transcribe(b"text", Language::Vi, "whisper-1"), Err(Error::InvalidAudio));
        local.vad = None;
        assert!(local.transcribe(&quiet(), Language::Vi, "whisper-1").is_err());
        assert_eq!((compact.stt_models(), compact.voices()), (&["tinyasr"][..], &["dl-x".to_owned()][..]));
    }

    #[test]
    fn each_voice_has_its_model() {
        let log = Log::default();
        let engine = local(&log);
        // 44 bytes of header, then 0.1 seconds of 16-bit samples.
        assert_eq!(engine.speak("chào", VAIS, Format::Wav, 1.0).unwrap().len(), 44 + 3200);
        assert_eq!(engine.speak("hello", "af_heart", Format::Wav, 1.0).unwrap().len(), 44 + 4800);
        assert_eq!(engine.speak("hello", "other", Format::Wav, 1.0), Err(Error::Failed("Voice disabled")));
        let small = compact(&log);
        assert_eq!(small.speak("chào", "dl-x", Format::Wav, 1.0).unwrap().len(), 44 + 4800);
        assert_eq!(taken(&log), ["dl-x: chào"]);
        small.speak("hello", "anna", Format::Wav, 1.0).unwrap();
        assert_eq!(taken(&log), ["dl-nora-grant: hello"]);
        // A name is offered only when its voice is installed.
        assert_eq!(with_names(&["dl-x".into(), "dl-nora-grant".into()]), ["anna", "dl-x", "dl-nora-grant"]);
        // Nothing listens on that port.
        assert!(matches!(small.speak("chào", "vi-maianh", Format::Wav, 1.0), Err(Error::Upstream(_))));
    }

    #[test]
    fn pieces_are_joined_with_a_pause() {
        let mut tone = Tone(1000, 2.0);
        let (pcm, rate) = synthesize(&mut tone, "Xin chào. ... Chào bạn!", 0, 1.0).unwrap();
        assert_eq!((rate, pcm.len()), (1000, (100 + 120 + 100) * 2));
        assert_eq!(pcm[..2], 32767_i16.to_le_bytes());
        assert!(synthesize(&mut tone, "Rỗng.", 0, 1.0).is_err());
        assert!(synthesize(&mut Tone(1000, f32::NAN), "Hỏng", 0, 1.0).is_err());
        assert_eq!(synthesize(&mut tone, &"Dài. ".repeat(2800), 0, 1.0), Err(Error::TooLong));
    }
}
