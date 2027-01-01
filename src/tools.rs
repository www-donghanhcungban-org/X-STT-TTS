//! Commands for operators: a smoke test, measurements and the voice list.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::api::{STT, TTS};
use crate::audio::{self, Format};
use crate::config::Settings;
use crate::engine::{Engine, Language, Speech};
use crate::{compact, telemetry};

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

/// Lower-case words without punctuation.
pub fn tokens(text: &str) -> Vec<String> {
    let plain: String =
        text.nfc().flat_map(char::to_lowercase).map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    plain.split_whitespace().map(str::to_owned).collect()
}

/// Fewest inserted, deleted and replaced words between two texts.
pub fn edits(words: &[String], heard: &[String]) -> usize {
    let mut row: Vec<usize> = (0..=heard.len()).collect();
    for (i, word) in words.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, item) in heard.iter().enumerate() {
            let replaced = corner + usize::from(word != item);
            corner = row[j + 1];
            row[j + 1] = replaced.min(corner + 1).min(row[j] + 1);
        }
    }
    row[heard.len()]
}

struct Client {
    agent: ureq::Agent,
    base: String,
    authorization: String,
}

impl Client {
    /// Talks to the server itself: no proxy from the environment.
    fn new(base: String, timeout: Duration) -> Self {
        let key = std::env::var("SPEECH_API_KEY").unwrap_or_default();
        let config = ureq::Agent::config_builder().proxy(None).timeout_global(Some(timeout)).build();
        Self { agent: config.new_agent(), base, authorization: format!("Bearer {key}") }
    }

    fn get(&self, path: &str) -> Outcome<Value> {
        let request = self.agent.get(format!("{}{path}", self.base));
        Ok(request.header("Authorization", &self.authorization).call()?.body_mut().read_json()?)
    }

    fn speak(&self, body: &Value) -> Outcome<(String, Vec<u8>)> {
        let request = self.agent.post(format!("{}{TTS}", self.base));
        let mut response = request.header("Authorization", &self.authorization).send_json(body)?;
        let kind = response.headers().get("content-type").and_then(|value| value.to_str().ok());
        let kind = kind.unwrap_or("").to_owned();
        Ok((kind, response.body_mut().with_config().limit(200 << 20).read_to_vec()?))
    }

    fn hear(&self, recording: &[u8], fields: &[(&str, &str)]) -> Outcome<Value> {
        let boundary = format!("xspeech-{}", telemetry::Trace::begin("", "").request_id);
        let mut body = Vec::new();
        for (name, value) in fields {
            let head = format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n");
            body.extend(format!("{head}{value}\r\n").bytes());
        }
        let disposition = "Content-Disposition: form-data; name=\"file\"; filename=\"recording\"";
        body.extend(format!("--{boundary}\r\n{disposition}\r\n\r\n").bytes());
        body.extend(recording);
        body.extend(format!("\r\n--{boundary}--\r\n").bytes());
        let request = self.agent.post(format!("{}{STT}", self.base));
        let mut response = request
            .header("Authorization", &self.authorization)
            .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
            .send(&body[..])?;
        Ok(response.body_mut().read_json()?)
    }
}

fn local() -> Outcome<String> {
    Ok(format!("http://127.0.0.1:{}", Settings::from_env()?.port))
}

/// For the container health check.
pub fn healthcheck() -> Outcome {
    Client::new(local()?, Duration::from_secs(3)).get("/readyz").map(drop)
}

/// Speak and hear two sentences on a running server with real weights.
pub fn smoke() -> Outcome {
    let base = std::env::var("SPEECH_URL").map_or_else(|_| local(), Ok)?;
    let client = Client::new(base.trim_end_matches('/').to_owned(), Duration::from_secs(300));
    client.get("/readyz")?;
    let catalog = client.get("/v1/audio/voices")?;
    let voices: Vec<_> =
        catalog["voices"].as_array().into_iter().flatten().filter_map(|voice| voice.as_str()).collect();
    // Query the target, since SPEECH_URL may point to a different profile from this process.
    let incomplete = "Incomplete voice catalog";
    let (vi, en) = if voices.contains(&"dl-bich-tinh") {
        if !voices.contains(&"dl-nora-grant") {
            return Err(incomplete.into());
        }
        ("dl-bich-tinh", Some("dl-nora-grant"))
    } else if voices.contains(&"vi-vais") {
        if voices.contains(&"af_heart") {
            ("vi-vais", Some("af_heart"))
        } else {
            let models = client.get("/v1/models")?;
            let data = models["data"].as_array().ok_or(incomplete)?;
            let ids: Vec<_> = data.iter().map(|model| model["id"].as_str()).collect();
            if ids.len() != 2 || !ids.contains(&Some("tinyasr")) || !ids.contains(&Some("x-tts")) {
                return Err(incomplete.into());
            }
            ("vi-vais", None)
        }
    } else {
        return Err(incomplete.into());
    };
    let sentences = [
        ("vi", "Xin chào các bạn. Hôm nay chúng ta cùng học tiếng Việt.", Some(vi)),
        ("en", "Welcome to our first English lesson. Let us practice speaking together.", en),
    ];
    for (language, sentence, voice) in sentences {
        let Some(voice) = voice else { continue };
        let started = Instant::now();
        let (kind, speech) = client.speak(&json!({"model": "x-tts", "voice": voice, "input": sentence}))?;
        let tts_s = started.elapsed().as_secs_f64();
        (kind == "audio/mpeg").then_some(()).ok_or("Invalid TTS audio")?;
        audio::decode(&speech)?;
        if let Some(folder) = std::env::var_os("SMOKE_OUTPUT").map(PathBuf::from) {
            std::fs::create_dir_all(&folder)?;
            std::fs::write(folder.join(format!("{language}.mp3")), &speech)?;
        }
        let webm = audio::convert(&speech, &["-i", "pipe:0", "-c:a", "libopus", "-f", "webm"])?;
        // Without a name, the server picks the model for the language.
        let fields = [("language", language), ("response_format", "verbose_json")];
        let started = Instant::now();
        let result = client.hear(&webm, &fields)?;
        let stt_s = started.elapsed().as_secs_f64();
        let heard = result["text"].as_str().unwrap_or("");
        let duration = result["duration"].as_f64().unwrap_or(0.0);
        let expected = tokens(sentence);
        let errors = edits(&expected, &tokens(heard));
        let report = json!({
            "voice": voice, "expected": sentence, "heard": heard, "audio_s": duration, "tts_s": tts_s,
            "stt_s": stt_s, "word_errors": errors, "words": expected.len(),
        });
        println!("{report}");
        let segments = result["segments"].as_array().map_or(&[][..], Vec::as_slice);
        let ordered = segments.iter().all(|segment| {
            let (start, end) = (segment["start"].as_f64(), segment["end"].as_f64());
            start >= Some(0.0) && start <= end && end <= Some(duration + 0.01)
        });
        if heard.is_empty() || segments.is_empty() || !ordered || errors * 2 > expected.len() {
            return Err("Unexpected transcript".into());
        }
    }
    Ok(())
}

struct Row {
    file: PathBuf,
    reference: Vec<String>,
    text: String,
}

/// CSV columns: file, language, reference. Paths are relative to the CSV.
fn rows(manifest: &Path, language: &str) -> Outcome<Vec<Row>> {
    let text = std::fs::read_to_string(manifest)?;
    let mut reader = csv::Reader::from_reader(text.trim_start_matches('\u{feff}').as_bytes());
    let mut rows = Vec::new();
    for row in reader.deserialize::<(String, String, String)>() {
        let (file, spoken, text) = row?;
        if spoken == language {
            let file = manifest.parent().unwrap_or(Path::new("")).join(file);
            rows.push(Row { file, reference: tokens(&text), text });
        }
    }
    if rows.is_empty() { Err("No matching recordings".into()) } else { Ok(rows) }
}

fn rounded(value: f64, digits: i32) -> f64 {
    let scale = 10_f64.powi(digits);
    (value * scale).round() / scale
}

fn median(times: &[f64]) -> f64 {
    let mut sorted = times.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) { (sorted[middle - 1] + sorted[middle]) / 2.0 } else { sorted[middle] }
}

// A silent recording can have an empty transcript, but missing fields are not measurements.
fn benchmark_sample(result: &Value) -> Outcome<(f64, &str)> {
    let duration = result["duration"]
        .as_f64()
        .filter(|seconds| (1.0 / audio::RATE as f64..=audio::MAX_SECONDS as f64).contains(seconds))
        .ok_or("Invalid benchmark audio duration")?;
    let text = result["text"].as_str().ok_or("Invalid benchmark transcript")?;
    Ok((duration, text))
}

/// Compare installed recognizers on the same files, through a running local server.
pub fn benchmark(manifest: &Path, language: &str, models: &[String]) -> Outcome {
    let client = Client::new(local()?, Duration::from_secs(300));
    let rows = rows(manifest, language)?;
    for model in models {
        let mut times = Vec::new();
        let (mut duration, mut errors, mut total, mut labeled) = (0.0, 0, 0, 0);
        for row in &rows {
            let content = std::fs::read(&row.file)?;
            let fields =
                [("model", model.as_str()), ("language", language), ("response_format", "verbose_json")];
            let started = Instant::now();
            let result = client.hear(&content, &fields)?;
            times.push(started.elapsed().as_secs_f64());
            let (seconds, text) = benchmark_sample(&result)?;
            duration += seconds;
            if !row.reference.is_empty() {
                errors += edits(&row.reference, &tokens(text));
                total += row.reference.len();
                labeled += 1;
            }
        }
        times.sort_by(f64::total_cmp);
        let wall: f64 = times.iter().sum();
        let report = json!({
            "model": model, "language": language, "n": times.len(), "audio_s": rounded(duration, 3),
            "wall_s": rounded(wall, 3), "rtf": rounded(wall / duration, 3),
            "p95_s": rounded(times[(times.len() * 95).div_ceil(100) - 1], 3),
            "labeled": labeled, "tokens": total, "errors": errors,
            "wer": (total > 0).then(|| rounded(errors as f64 / total as f64, 4)),
        });
        println!("{report}");
    }
    Ok(())
}

/// Peak memory of this process, from the Linux kernel.
fn peak_mib() -> Outcome<u64> {
    let status = std::fs::read_to_string("/proc/self/status")?;
    let line = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    let kib = line.and_then(|rest| rest.trim().strip_suffix(" kB")).ok_or("No memory figures")?;
    Ok(kib.trim().parse::<u64>()?.div_ceil(1024))
}

/// Measure start time, memory, STT and TTS in this process, without HTTP.
pub fn profile(manifest: &Path, model: &str, language: &str, repeats: usize) -> Outcome {
    if !(1..=30).contains(&repeats) {
        return Err("Expected 1 to 30 repeats".into());
    }
    let settings = Settings::from_env()?;
    let rows = rows(manifest, language)?;
    let prompt = rows.iter().find(|row| !row.reference.is_empty()).ok_or("Supply at least one reference")?;
    let started = Instant::now();
    let engine = Engine::open(&settings)?;
    let startup = started.elapsed().as_secs_f64();
    let load_peak = peak_mib()?;
    let choices = if language == "vi" { ["dl-bich-tinh", "vi-vais"] } else { ["dl-nora-grant", "af_heart"] };
    let voice = choices.into_iter().find(|name| engine.voices().iter().any(|voice| voice == name));
    let voice = voice.ok_or("No voice for this language")?;
    let spoken = if language == "vi" { Language::Vi } else { Language::En };
    let (mut stt, mut tts, mut errors) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..repeats {
        let (mut elapsed, mut count) = (0.0, 0);
        for row in &rows {
            let data = std::fs::read(&row.file)?;
            let started = Instant::now();
            let result = engine.transcribe(&data, spoken, model)?;
            elapsed += started.elapsed().as_secs_f64();
            if !row.reference.is_empty() {
                count += edits(&row.reference, &tokens(&result.text));
            }
        }
        stt.push(rounded(elapsed, 3));
        errors.push(count);
        let started = Instant::now();
        engine.speak(&prompt.text, voice, Format::Mp3, 1.0)?;
        tts.push(rounded(started.elapsed().as_secs_f64(), 3));
    }
    let words: usize = rows.iter().map(|row| row.reference.len()).sum();
    let report = json!({
        "profile": settings.profile.name(), "model": model, "threads": settings.threads,
        "startup_s": rounded(startup, 3), "load_peak_mib": load_peak, "peak_mib": peak_mib()?,
        "recordings": rows.len(), "tokens": words, "edits": errors,
        "median_stt_s": median(&stt), "median_tts_s": median(&tts), "stt_s": stt, "tts_s": tts,
    });
    println!("{report}");
    Ok(())
}

/// The DongLao voices with gender, language and region.
pub fn voices() -> Outcome {
    for voice in compact::catalog(&Settings::from_env()?.models)? {
        println!("dl-{}\t{}\t{}\t{}\t{}", voice.id, voice.name, voice.gender, voice.lang, voice.region);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_errors() {
        let count = |a: &str, b: &str| edits(&tokens(a), &tokens(b));
        assert_eq!(count("Xin chào, các bạn!", "xin CHÀO các bạn"), 0);
        assert_eq!(count("một hai ba bốn", "một ba bốn năm"), 2);
        assert_eq!((count("a b c", ""), count("", "a b"), count("", "")), (3, 2, 0));
        assert_eq!(count("a b c d", "a x c d"), 1);
        // The same letter written in two ways.
        assert_eq!(count("Vi\u{1ec7}t", "Vie\u{323}\u{302}t"), 0);
    }

    #[test]
    fn manifests_pick_one_language() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("labels.csv");
        let text = "\u{feff}file,language,reference\na.wav,vi,\"Chào, bạn\"\nb.wav,en,Hello\nc.wav,vi,\n";
        std::fs::write(&path, text).unwrap();
        let found = rows(&path, "vi").unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(
            (found[0].file.clone(), found[0].text.as_str()),
            (folder.path().join("a.wav"), "Chào, bạn")
        );
        assert!(found[1].reference.is_empty());
        assert!(rows(&path, "fr").is_err());
    }

    #[test]
    fn benchmark_distinguishes_silence_from_invalid_measurements() {
        for duration in [1.0 / audio::RATE as f64, audio::MAX_SECONDS as f64] {
            let sample = json!({"duration": duration, "text": ""});
            assert_eq!(benchmark_sample(&sample).unwrap(), (duration, ""));
        }
        for sample in [
            json!({"text": "hello"}),
            json!({"duration": null, "text": ""}),
            json!({"duration": "1", "text": ""}),
            json!({"duration": -1, "text": ""}),
            json!({"duration": 0, "text": ""}),
            json!({"duration": 1e-300, "text": ""}),
            json!({"duration": audio::MAX_SECONDS + 1, "text": ""}),
            json!({"duration": 1}),
            json!({"duration": 1, "text": null}),
            json!({"duration": 1, "text": 0}),
        ] {
            assert!(benchmark_sample(&sample).is_err(), "{sample}");
        }
    }

    #[test]
    fn small_numbers() {
        assert_eq!((median(&[3.0, 1.0, 2.0]), median(&[4.0, 1.0])), (2.0, 2.5));
        assert_eq!(rounded(1.23456, 3), 1.235);
        assert!(peak_mib().unwrap() > 0);
    }
}
