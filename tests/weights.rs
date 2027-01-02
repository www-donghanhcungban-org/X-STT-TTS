//! The adapters around the native models, with the real weights.
//!
//! Needs `xspeech models` for the three profiles in one folder, named by `SPEECH_MODELS`:
//! `cargo test --features weights --test weights`. A plain `cargo test` never needs weights.

use std::io::{Read, Write};
use std::process::Command;
use std::sync::OnceLock;

use xspeech::audio::{self, Format};
use xspeech::compact::DongLao;
use xspeech::config::Settings;
use xspeech::engine::{Engine, Language, Narrator, Speech};
use xspeech::error::Error;
use xspeech::tools::{edits, tokens};

const VI: &str = "Xin chào các bạn. Hôm nay chúng ta cùng học tiếng Việt.";
const EN: &str = "Welcome to our first English lesson. Let us practice speaking together.";

fn folder() -> String {
    std::env::var("SPEECH_MODELS").expect("SPEECH_MODELS names the folder with the weights")
}

fn open(extra: &[(&str, &str)]) -> Engine {
    let models = folder();
    let all = [("SPEECH_MODELS", models.as_str()), ("SPEECH_THREADS", "4")];
    Engine::open(&Settings::load(all.into_iter().chain(extra.iter().copied())).unwrap()).unwrap()
}

fn compact() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| open(&[]))
}

fn heard(engine: &Engine, speech: &[u8], language: Language, model: &str, expected: &str) -> String {
    let result = engine.transcribe(speech, language, model).unwrap();
    let words = tokens(expected);
    assert!(edits(&words, &tokens(&result.text)) * 4 <= words.len(), "{model}: {}", result.text);
    assert!(result.segments.iter().all(|s| 0.0 <= s.start && s.start < s.end && s.end <= result.duration));
    result.language
}

#[test]
fn compact_speaks_and_hears_both_languages() {
    let engine = compact();
    assert_eq!(engine.voices().len(), 659);
    for (text, voice, language) in [(VI, "dl-bich-tinh", Language::Vi), (EN, "dl-nora-grant", Language::En)] {
        let speech = engine.speak(text, voice, Format::Mp3, 1.0).unwrap();
        assert_eq!(engine.speak(text, voice, Format::Mp3, 1.0).unwrap(), speech, "the seed is fixed");
        assert_eq!(engine.identify(&speech), Ok(language));
        for asked in [Language::Auto, language] {
            assert_eq!(heard(engine, &speech, asked, "tinyasr", text), language.code());
            assert_eq!(heard(engine, &speech, asked, "whisper-1", text), language.code());
        }
        assert!(!engine.transcribe(&speech, language, "tinyasr").unwrap().words.is_empty());
    }
}

#[test]
fn parallel_calls_give_the_same_answers() {
    let engine = compact();
    let alone = |text, voice, language| {
        let speech = engine.speak(text, voice, Format::Wav, 1.0).unwrap();
        let heard = engine.transcribe(&speech, language, "tinyasr").unwrap();
        (speech, heard.text)
    };
    let jobs = [(VI, "bao-an", Language::Vi), (EN, "joseph", Language::En)];
    let expected = jobs.map(|(text, voice, language)| alone(text, voice, language));
    std::thread::scope(|scope| {
        let calls: Vec<_> = (0..6)
            .map(|i| {
                let (text, voice, language) = jobs[i % 2];
                scope.spawn(move || alone(text, voice, language))
            })
            .collect();
        for (i, call) in calls.into_iter().enumerate() {
            assert!(call.join().unwrap() == expected[i % 2], "call {i}");
        }
    });
}

#[test]
fn a_forced_language_does_not_stay() {
    let engine = compact();
    assert_eq!(engine.voices()[..4], ["bao-an", "my-duyen", "anna", "joseph"]);
    let speech = engine.speak(EN, "anna", Format::Wav, 1.0).unwrap();
    engine.transcribe(&speech, Language::Vi, "whisper-1").unwrap();
    assert_eq!(heard(engine, &speech, Language::Auto, "whisper-1", EN), "en");
}

#[test]
fn silence_gives_no_text() {
    let engine = compact();
    let silence = audio::encode(vec![0; 2 * 16_000], 16_000, Format::Wav, 1.0).unwrap();
    assert_eq!(engine.identify(&silence), Ok(Language::Vi));
    for model in ["tinyasr", "whisper-1"] {
        assert_eq!(engine.transcribe(&silence, Language::Auto, model).unwrap().text, "");
    }
}

#[test]
fn donglao_refuses_what_it_cannot_say() {
    let voices = DongLao::open(folder().as_ref(), 4).unwrap();
    assert_eq!(voices.generate(" ", "dl-bich-tinh"), Err(Error::Failed("Nothing to say")));
    for name in ["dl-../../secret.npy", "/etc/passwd", "bich-tinh"] {
        assert_eq!(voices.generate("chào", name), Err(Error::Failed("Voice disabled")));
    }
}

#[test]
fn the_other_profiles_speak_and_hear() {
    let bilingual = open(&[("SPEECH_PROFILE", "bilingual")]);
    assert_eq!(bilingual.stt_models(), ["whisper-large-v3-turbo"]);
    let english = bilingual.speak(EN, "af_heart", Format::Wav, 1.25).unwrap();
    assert_eq!(heard(&bilingual, &english, Language::Auto, "whisper-1", EN), "en");
    // VAIS speaks differently each time, and TinyASR misses the greeting in about a third of its recordings.
    let vais = bilingual.speak(VI, "vi-vais", Format::Wav, 1.0).unwrap();
    assert!(audio::decode(&vais).unwrap().len() > 16_000, "more than a second");
    drop(bilingual);

    let remote = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", remote.local_addr().unwrap());
    let vieneu = [("VIENEU_URL", url.as_str()), ("VIENEU_API_KEY", "k")];
    let small = open(&[("SPEECH_PROFILE", "vi-cpu"), vieneu[0], vieneu[1]]);
    assert_eq!(small.stt_models(), ["tinyasr"]);
    assert_eq!(small.voices(), ["vi-vais", "vi-haidang", "vi-maianh"]);
    let vietnamese = compact().speak(VI, "dl-bich-tinh", Format::Wav, 1.0).unwrap();
    assert_eq!(heard(&small, &vietnamese, Language::Auto, "tinyasr", VI), "vi");
    assert_eq!(small.speak(EN, "af_heart", Format::Wav, 1.0), Err(Error::Failed("Voice disabled")));
    let answering = std::thread::spawn(move || {
        let (mut stream, _) = remote.accept().unwrap();
        let mut request = [0; 4096];
        assert!(stream.read(&mut request).unwrap() > 0);
        let head = "HTTP/1.1 200 OK\r\ncontent-type: audio/pcm; rate=48000\r\ncontent-length: 9600\r\n\r\n";
        stream.write_all(&[head.as_bytes(), &[0; 9600]].concat()).unwrap();
        // Reading to the end keeps the answer whole when the body of the request came later.
        let _ = stream.read_to_end(&mut Vec::new());
    });
    let speech = small.speak(VI, "vi-maianh", Format::Wav, 1.0).unwrap();
    assert_eq!(audio::decode(&speech).unwrap().len(), 1_600, "0.1 s from the VieNeu server");
    drop(small);
    answering.join().unwrap();
}

/// The measuring command and the voice list, as an operator runs them.
#[test]
fn commands_with_weights() {
    let files = tempfile::tempdir().unwrap();
    let speech = compact().speak(VI, "dl-bich-tinh", Format::Wav, 1.0).unwrap();
    std::fs::write(files.path().join("a.wav"), speech).unwrap();
    let manifest = files.path().join("labels.csv");
    std::fs::write(&manifest, format!("file,language,reference\na.wav,vi,\"{VI}\"\na.wav,vi,\na.wav,en,x\n"))
        .unwrap();
    let run = |arguments: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_xspeech"));
        let output = command
            .args(arguments)
            .env("SPEECH_ENGLISH_STT", "tinyasr")
            .env_remove("SPEECH_CT2_DIR")
            .output()
            .unwrap();
        (output.status.code(), String::from_utf8(output.stdout).unwrap())
    };
    let path = manifest.to_str().unwrap();
    let (code, report) = run(&["profile", path, "vi", "tinyasr"]);
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(
        (code, &report["recordings"], report["stt_s"].as_array().unwrap().len()),
        (Some(0), &2.into(), 3)
    );
    assert!(report["peak_mib"].as_u64() > Some(100));
    assert_eq!(run(&["profile", path, "en", "tinyasr", "1"]).0, Some(0));
    assert_eq!(run(&["profile", path, "vi", "tinyasr", "many"]).0, Some(1));
    let (code, list) = run(&["voices"]);
    assert_eq!((code, list.lines().count()), (Some(0), 655));
    assert!(list.starts_with("dl-"));
}

#[test]
fn the_program_serves_and_stops() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    let xspeech = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_xspeech"));
        command.env("SPEECH_ENGLISH_STT", "tinyasr").env("SPEECH_PORT", &port);
        command.env("SPEECH_API_KEY", "test-only".repeat(3)).env_remove("SPEECH_CT2_DIR");
        command
    };
    let refused = xspeech().output().unwrap();
    assert_eq!(refused.status.code(), Some(1));
    assert!(String::from_utf8(refused.stderr).unwrap().contains("cannot serve"));
    drop(taken);
    let mut server = xspeech().spawn().unwrap();
    let ready = (0..200).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(50));
        xspeech().arg("healthcheck").output().unwrap().status.success()
    });
    let stopped = Command::new("kill").arg(server.id().to_string()).status().unwrap();
    assert!(ready && stopped.success());
    assert_eq!(server.wait().unwrap().code(), Some(0));
}

/// `SPEECH_CT2_DIR` names any multilingual Whisper in CTranslate2 format. Whisper tiny is enough.
#[cfg(feature = "accelerated")]
#[test]
fn ctranslate2_replaces_whisper() {
    let folder = std::env::var("SPEECH_CT2_DIR").expect("SPEECH_CT2_DIR names a CTranslate2 model");
    let engine = open(&[("SPEECH_PROFILE", "bilingual"), ("SPEECH_CT2_DIR", &folder)]);
    assert_eq!(engine.stt_models(), ["whisper-local"]);
    let speech = compact().speak(EN, "dl-nora-grant", Format::Wav, 1.0).unwrap();
    assert_eq!(heard(&engine, &speech, Language::Auto, "whisper-local", EN), "en");
    assert_eq!(heard(&engine, &speech, Language::En, "whisper-1", EN), "en");

    drop(engine);
    let local = open(&[("SPEECH_ENGLISH_STT", "ct2"), ("SPEECH_CT2_DIR", &folder)]);
    assert_eq!(local.stt_models(), ["tinyasr", "whisper-local"]);
    assert_eq!(heard(&local, &speech, Language::En, "whisper-local", EN), "en");
    drop(local);

    // Below the voice detector: a word said many times makes the model repeat itself, so it tries
    // again with variety. It always gives up in time.
    use xspeech::engine::Recognizer;
    let mut model = xspeech::ct2::Ct2::open(folder.as_ref(), false, 4).unwrap();
    let noise: Vec<f32> = (0..48_000).map(|i| ((i * 7919 % 2003) as f32 / 2003.0 - 0.5) * 0.2).collect();
    let repeated = "một một một một một một một một. ".repeat(3);
    let repeated = compact().speak(&repeated, "dl-bich-tinh", Format::Wav, 1.0).unwrap();
    model.hear(&audio::decode(&repeated).unwrap(), Language::Vi).unwrap();
    for sound in [vec![0.0; 16_000], noise] {
        assert!(tokens(&model.hear(&sound, Language::Vi).unwrap().0).len() < 40);
    }
    let error = |path: &str, cuda| xspeech::ct2::Ct2::open(path.as_ref(), cuda, 1).err().unwrap().to_string();
    assert!(error("/nowhere", false).contains("model.bin"));
    assert!(error(&folder, true).contains("cannot load"), "this build has no CUDA");
}

#[test]
fn compact_recovers_isolated_english_without_transcribing_silence_or_tones() {
    let engine = compact();
    for word in ["apple", "paper", "school"] {
        let speech = engine.speak(word, "dl-nora-grant", Format::Mp3, 1.0).unwrap();
        assert_eq!(heard(engine, &speech, Language::En, "tinyasr", word), "en");
    }
    // A pause after the word can trigger end-of-turn before the end of the file.
    let speech = engine.speak("black", "dl-nora-grant", Format::Mp3, 1.0).unwrap();
    let mut pcm = audio::decode(&speech).unwrap();
    assert!(pcm.len() < 28_800);
    pcm.resize(28_800, 0.0);
    let padded = audio::encode(audio::pcm(&pcm), 16_000, Format::Wav, 1.0).unwrap();
    assert_eq!(heard(engine, &padded, Language::En, "tinyasr", "black"), "en");
    let tone = (0..16_000)
        .map(|i| (12_000.0 * (std::f32::consts::TAU * 440.0 * i as f32 / 16_000.0).sin()) as i16)
        .flat_map(i16::to_le_bytes)
        .collect();
    for samples in [vec![0; 8_000], vec![0; 64_000], tone] {
        let wav = audio::encode(samples, 16_000, Format::Wav, 1.0).unwrap();
        let result = engine.transcribe(&wav, Language::En, "tinyasr").unwrap();
        assert!(result.text.is_empty() && result.words.is_empty());
    }
}

#[test]
fn short_paths_are_opt_in_and_do_not_change_decoding() {
    use flate2::read::GzDecoder;
    use xspeech::models;
    let load = |name| {
        let mut data = Vec::new();
        let file = std::fs::File::open(std::path::Path::new(&folder()).join(name)).unwrap();
        GzDecoder::new(file).read_to_end(&mut data).unwrap();
        data
    };
    let model =
        tinyasr::Models::load(tinyasr::Files { asr: &load(models::TINY_EN), vad: &load(models::TINY_VAD) })
            .unwrap();
    let run = |pcm: &[f32], capture| {
        let mut job = tinyasr::Transcription::new(&model, "en", 12).unwrap();
        job.prefer_short_speech();
        if capture {
            job.capture_short_paths();
        }
        job.push(pcm);
        job.finish();
        let words = job.by_ref().flatten().map(|w| w.text).collect::<Vec<_>>();
        (words, job.take_short_paths())
    };
    let speech = compact().speak("paper", "dl-nora-grant", Format::Mp3, 1.0).unwrap();
    let mut pcm = audio::decode(&speech).unwrap();
    let (normal, hidden) = run(&pcm, false);
    let (measured, paths) = run(&pcm, true);
    assert_eq!(normal, measured);
    assert!(hidden.is_empty() && (1..=12).contains(&paths.len()));
    assert!(paths.iter().all(|(score, _)| score.is_finite()));
    pcm.resize(32_001, 0.0);
    assert!(run(&pcm, true).1.is_empty());
    assert!(run(&[0.; 16000], true).1.is_empty());
}

#[test]
fn donglao_applies_local_pronunciations_per_voice() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("rules.json");
    let mut tts = DongLao::open(folder().as_ref(), 2).unwrap();
    let voice = "dl-nora-grant";
    let other = "dl-ethan-vance";
    let original = tts.generate("Please check the OTP.", other).unwrap();
    let reference = tts.generate("Please check the code.", voice).unwrap();
    let isolated = tts.generate("paper", voice).unwrap();
    let phones = tts.pieces("paper")[0].0.clone();
    let rules = serde_json::json!([
        {"voice":voice,"term":"OTP","say":"code"},
        {"voice":voice,"term":"testword","phonemes":phones}
    ]);
    std::fs::write(&file, rules.to_string()).unwrap();
    tts.load_pronunciations(&file).unwrap();
    assert!(tts.generate("Please check the OTP.", voice).unwrap() == reference);
    assert!(tts.generate("Please check the OTP.", other).unwrap() == original);
    assert!(tts.generate("testword", voice).unwrap() == isolated);
}

#[test]
fn the_engine_loads_the_pronunciation_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("rules.json");
    let voice = "dl-nora-grant";
    std::fs::write(&file, serde_json::json!([{"voice":voice,"term":"OTP","say":"code"}]).to_string())
        .unwrap();
    let engine = open(&[("SPEECH_PRONUNCIATIONS", file.to_str().unwrap())]);
    let speak = |engine: &Engine, text| engine.speak(text, voice, Format::Wav, 1.0).unwrap();
    assert!(speak(&engine, "The OTP.") == speak(compact(), "The code."));
}
