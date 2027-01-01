//! The real server without models, for the contract fuzzer and the process tests.
//!
//! It "hears" the last text it spoke, or `FAKE_TRANSCRIPT` when that is set.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use xspeech::audio::{self, Format};
use xspeech::config::{Profile, Settings};
use xspeech::engine::{Language, Segment, Speech, Transcript};
use xspeech::error::Result;
use xspeech::{api, serve, telemetry};

struct Fake {
    stt: &'static [&'static str],
    voices: Vec<String>,
    spoken: Mutex<String>,
}

impl Speech for Fake {
    fn stt_models(&self) -> &[&'static str] {
        self.stt
    }

    fn voices(&self) -> &[String] {
        &self.voices
    }

    fn speak(&self, text: &str, _: &str, format: Format, speed: f64) -> Result<Vec<u8>> {
        assert!(text != "panic", "private words");
        if let Some(ms) = text.strip_prefix("sleep ") {
            println!("speaking");
            std::thread::sleep(Duration::from_millis(ms.parse().unwrap_or(0)));
            return Ok(b"done".to_vec());
        }
        *self.spoken.lock().unwrap() = text.to_owned();
        audio::encode(vec![1; 48_000], 24_000, format, speed)
    }

    fn identify(&self, _: &[u8]) -> Result<Language> {
        Ok(Language::Vi)
    }

    fn transcribe(&self, _: &[u8], language: Language, _: &str) -> Result<Transcript> {
        let text = std::env::var("FAKE_TRANSCRIPT").unwrap_or_else(|_| self.spoken.lock().unwrap().clone());
        let segments = vec![Segment { id: 0, start: 0.0, end: 1.0, text: text.clone() }];
        Ok(Transcript { text, language: language.code().into(), duration: 1.0, segments, words: vec![] })
    }
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    telemetry::install_panic_hook();
    let settings = Settings::from_env()?;
    let (stt, voices): (&[_], &[&str]) = match settings.profile {
        Profile::Compact => (&["tinyasr", "whisper-large-v3-turbo"], &["dl-bich-tinh", "dl-nora-grant"]),
        Profile::Bilingual => (&["whisper-large-v3-turbo"], &["vi-vais", "af_heart"]),
        Profile::ViCpu => (&["tinyasr"], &["vi-vais"]),
    };
    let omitted = std::env::var("FAKE_OMIT_VOICE").unwrap_or_default();
    let voices = voices.iter().copied().filter(|&name| name != omitted).map(String::from).collect();
    let fake = Fake { stt, voices, spoken: Mutex::default() };
    let router = api::router(Arc::new(fake), &settings, settings.serving_key()?);
    serve::run(router, &settings)?;
    Ok(())
}
