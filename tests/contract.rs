//! The HTTP contract, checked through the real router with models that only pretend.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use xspeech::api::{self, OPENAPI, PROBLEM, STT, TTS};
use xspeech::audio::Format;
use xspeech::config::Settings;
use xspeech::engine::{Language, Segment, Speech, Transcript};
use xspeech::error::{Error, Result};
use xspeech::telemetry;

const KEY: &str = "0123456789abcdef0123456789abcdef";
const BOUNDARY: &str = "x-boundary";
const TURBO: &str = "whisper-large-v3-turbo";

/// Says what it was asked. Can fail, panic or hold a call until the test lets go.
struct Fake {
    stt: Vec<&'static str>,
    voices: Vec<String>,
    calls: Mutex<Vec<String>>,
    running: Mutex<HashMap<String, usize>>,
    /// Calls that one model may get at the same time.
    width: AtomicUsize,
    broken: Mutex<HashMap<&'static str, Error>>,
    held: Mutex<bool>,
    released: Condvar,
    started: tokio::sync::Semaphore,
}

impl Fake {
    fn new(stt: &[&'static str], voices: &[&str]) -> Arc<Self> {
        Arc::new(Self {
            stt: stt.to_vec(),
            voices: voices.iter().map(|&name| name.to_owned()).collect(),
            calls: Mutex::default(),
            running: Mutex::default(),
            width: AtomicUsize::new(1),
            broken: Mutex::default(),
            held: Mutex::new(false),
            released: Condvar::new(),
            started: tokio::sync::Semaphore::new(0),
        })
    }

    fn hold(&self, held: bool) {
        *self.held.lock().unwrap() = held;
        self.released.notify_all();
    }

    fn calls(&self) -> Vec<String> {
        std::mem::take(&mut self.calls.lock().unwrap())
    }

    fn fail(&self, name: &'static str, error: Error) {
        self.broken.lock().unwrap().insert(name, error);
    }

    fn work(&self, name: &str, call: String) -> Result<()> {
        {
            let mut running = self.running.lock().unwrap();
            let count = running.entry(name.to_owned()).or_default();
            *count += 1;
            assert!(*count <= self.width.load(Relaxed), "too many calls for one model");
        }
        self.calls.lock().unwrap().push(call);
        if name != "tinyasr" {
            self.started.add_permits(1);
            let held = self.held.lock().unwrap();
            drop(self.released.wait_while(held, |held| *held).unwrap());
        }
        *self.running.lock().unwrap().get_mut(name).unwrap() -= 1;
        self.broken.lock().unwrap().get(name).map_or(Ok(()), |error| Err(*error))
    }
}

impl Speech for Fake {
    fn stt_models(&self) -> &[&'static str] {
        &self.stt
    }

    fn voices(&self) -> &[String] {
        &self.voices
    }

    fn speak(&self, text: &str, voice: &str, format: Format, speed: f64) -> Result<Vec<u8>> {
        assert!(!text.contains("panic"), "private words");
        self.work("speak", format!("{text}|{voice}|{}|{speed}", format.mime()))?;
        Ok(b"audio".to_vec())
    }

    fn identify(&self, data: &[u8]) -> Result<Language> {
        self.work("identify", "identify".into())?;
        Ok(if data == b"en" { Language::En } else { Language::Vi })
    }

    fn transcribe(&self, _: &[u8], language: Language, model: &str) -> Result<Transcript> {
        self.work(model, format!("{} {model}", language.code()))?;
        Ok(Transcript {
            text: "Xin chào".into(),
            language: language.code().into(),
            duration: 61.0,
            segments: vec![Segment { id: 0, start: 0.04, end: 60.01, text: "Xin chào".into() }],
            words: vec![],
        })
    }
}

/// One loaded model, as in the `bilingual` profile.
fn single() -> Arc<Fake> {
    Fake::new(&[TURBO], &["vi-vais", "af_heart"])
}

/// TinyASR and Whisper side by side, as in the `compact` profile.
fn dual() -> Arc<Fake> {
    Fake::new(&["tinyasr", TURBO], &["dl-bich-tinh"])
}

fn serve(fake: &Arc<Fake>, extra: &[(&str, &str)]) -> Router {
    telemetry::CAPTURE.get_or_init(Mutex::default);
    let bilingual = !fake.stt.contains(&"tinyasr");
    let profile = if bilingual { "bilingual" } else { "compact" };
    let all = [("SPEECH_API_KEY", KEY), ("SPEECH_PROFILE", profile), ("SPEECH_RATE_PER_MINUTE", "1000")];
    let settings = Settings::load(all.into_iter().chain(extra.iter().copied())).unwrap();
    api::router(fake.clone(), &settings, settings.serving_key().unwrap())
}

struct Answer {
    status: u16,
    headers: HeaderMap,
    body: Bytes,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }

    fn text(&self) -> &str {
        std::str::from_utf8(&self.body).unwrap()
    }

    fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", |value| value.to_str().unwrap())
    }

    fn code(&self) -> String {
        let body = self.json();
        assert_eq!(self.header("content-type"), PROBLEM);
        assert_eq!(body["status"], self.status);
        assert_eq!(body["request_id"], self.header("x-request-id"));
        assert_eq!(body["trace_id"].as_str().unwrap().len(), 32);
        assert!(body["type"].as_str().unwrap().starts_with("urn:xspeech:error:"));
        assert!(!body["title"].as_str().unwrap().is_empty() && !body["detail"].as_str().unwrap().is_empty());
        body["error"]["code"].as_str().unwrap().to_owned()
    }
}

async fn send(app: &Router, request: Request<Body>) -> Answer {
    let response = app.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let body = body.collect().await.unwrap().to_bytes();
    Answer { status: parts.status.as_u16(), headers: parts.headers, body }
}

fn ask(method: Method, path: &str) -> axum::http::request::Builder {
    Request::builder().method(method).uri(path).header("authorization", format!("Bearer {KEY}"))
}

async fn get(app: &Router, path: &str) -> Answer {
    send(app, ask(Method::GET, path).body(Body::empty()).unwrap()).await
}

async fn speak(app: &Router, body: &Value) -> Answer {
    let request = ask(Method::POST, TTS).header("content-type", "application/json");
    send(app, request.body(body.to_string().into()).unwrap()).await
}

fn form(file: Option<&[u8]>, fields: &[(&str, &str)]) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, value) in fields {
        body.extend(
            format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                .bytes(),
        );
    }
    if let Some(data) = file {
        let head =
            "Content-Disposition: form-data; name=\"file\"; filename=\"a.webm\"\r\nContent-Type: audio/webm";
        body.extend(format!("--{BOUNDARY}\r\n{head}\r\n\r\n").bytes());
        body.extend_from_slice(data);
        body.extend(b"\r\n");
    }
    body.extend(format!("--{BOUNDARY}--\r\n").bytes());
    body
}

async fn post_form(app: &Router, body: Vec<u8>) -> Answer {
    let kind = format!("multipart/form-data; boundary={BOUNDARY}");
    send(app, ask(Method::POST, STT).header("content-type", kind).body(body.into()).unwrap()).await
}

async fn hear(app: &Router, fields: &[(&str, &str)]) -> Answer {
    post_form(app, form(Some(b"en"), fields)).await
}

fn sentence() -> Value {
    json!({"voice": "vi-vais", "input": "Xin chào!", "speed": 1.15, "model": "x-tts", "response_format": "mp3"})
}

fn with(changes: Value) -> Value {
    let mut body = sentence();
    body.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
    body
}

/// Tests run at the same time and share the log, so each one looks for its own request.
fn logged(id: &str) -> Vec<Value> {
    let lines = telemetry::CAPTURE.get_or_init(Mutex::default).lock().unwrap();
    let parsed = lines.iter().map(|line| serde_json::from_str::<Value>(line).unwrap());
    parsed.filter(|line| line["request_id"] == id).collect()
}

#[tokio::test]
async fn access() {
    let app = serve(&single(), &[]);
    assert_eq!(get(&app, "/readyz").await.json(), json!({"status": "ready"}));
    assert_eq!(get(&app, "/v1/audio/voices").await.json(), json!({"voices": ["vi-vais", "af_heart"]}));
    let models = get(&app, "/v1/models").await.json();
    assert_eq!((&models["data"][0]["id"], &models["data"][1]["id"]), (&json!(TURBO), &json!("x-tts")));
    for path in [TTS, STT] {
        let request = Request::post(path).header("authorization", "Bearer wrong");
        let refused = send(&app, request.body("not checked".into()).unwrap()).await;
        assert_eq!((refused.status, refused.header("www-authenticate")), (401, "Bearer"));
    }
}

#[tokio::test]
async fn the_contract_file_describes_the_server() {
    let app = serve(&single(), &[]);
    let contract: Value = serde_json::from_str(OPENAPI).unwrap();
    assert_eq!(contract["info"]["version"], env!("CARGO_PKG_VERSION"));
    let mut public = Vec::new();
    for (path, methods) in contract["paths"].as_object().unwrap() {
        for method in methods.as_object().unwrap().keys() {
            let method = Method::from_bytes(method.to_uppercase().as_bytes()).unwrap();
            let bare = Request::builder().method(method.clone()).uri(path).body(Body::empty()).unwrap();
            if send(&app, bare).await.status != 401 {
                public.push(path.as_str());
            }
            let known = send(&app, ask(method, path).body(Body::empty()).unwrap()).await;
            assert!(![404, 405].contains(&known.status), "{path}");
        }
    }
    assert_eq!(public, ["/healthz", "/readyz"]);
    let names = |schema: &Value| -> HashSet<String> {
        schema.as_array().unwrap().iter().map(|name| name.as_str().unwrap().to_owned()).collect()
    };
    let schemas = contract["components"]["schemas"].as_object().unwrap();
    let (_, body) = schemas.iter().find(|(name, _)| name.starts_with("Body_")).unwrap();
    let accepted: HashSet<_> = api::STT_FAILED.iter().map(|(name, _)| (*name).to_owned()).collect();
    assert_eq!(names(&body["properties"]["model"]["anyOf"][0]["enum"]), accepted);
    for (field, property) in body["properties"].as_object().unwrap() {
        for value in property["enum"].as_array().into_iter().flatten() {
            let answer = hear(&app, &[(field, value.as_str().unwrap())]).await;
            assert_eq!(answer.status, 200, "{field}={value}");
        }
    }
    for (field, property) in schemas["Speech"]["properties"].as_object().unwrap() {
        for value in property["enum"].as_array().into_iter().flatten() {
            assert_eq!(speak(&app, &with(json!({field: value}))).await.status, 200, "{field}={value}");
        }
    }
    let served = send(&app, Request::get("/openapi.json").body(Body::empty()).unwrap()).await;
    assert_eq!(served.status, 401);
    assert_eq!(get(&app, "/openapi.json").await.json(), contract);
}

#[tokio::test]
async fn documented_speech_examples_match_the_installed_catalog() {
    let contract: Value = serde_json::from_str(OPENAPI).unwrap();
    let media = &contract["paths"][TTS]["post"]["requestBody"]["content"]["application/json"];
    let examples = media["examples"].as_object().unwrap();
    for voices in [&["dl-bich-tinh", "dl-nora-grant"][..], &["vi-vais", "af_heart"], &["vi-vais"]] {
        let app = serve(&Fake::new(&["tinyasr"], voices), &[]);
        let catalog = get(&app, "/v1/audio/voices").await.json();
        let available = catalog["voices"].as_array().unwrap();
        let mut accepted = HashSet::new();
        for example in examples.values() {
            let request = &example["value"];
            let response = speak(&app, request).await;
            if available.contains(&request["voice"]) {
                assert_eq!(response.status, 200);
                accepted.insert(request["voice"].as_str().unwrap());
            } else {
                assert_eq!((response.status, response.code().as_str()), (422, "unknown_voice"));
            }
        }
        assert_eq!(accepted, voices.iter().copied().collect());
    }
}

#[tokio::test]
async fn every_error_has_problem_details() {
    let app = serve(&single(), &[]);
    let missing = get(&app, "/missing").await;
    assert_eq!((missing.status, missing.code().as_str()), (404, "not_found"));
    let method = get(&app, TTS).await;
    assert_eq!(
        (method.status, method.code().as_str(), method.header("allow")),
        (405, "method_not_allowed", "POST")
    );
    let empty = speak(&app, &json!({})).await;
    assert_eq!((empty.status, empty.code().as_str()), (422, "invalid_request"));
    let voice = speak(&app, &with(json!({"voice": "x"}))).await;
    assert_eq!((voice.status, voice.code().as_str()), (422, "unknown_voice"));
    let bare = send(&app, Request::get("/missing").body(Body::empty()).unwrap()).await;
    assert_eq!((bare.status, bare.code().as_str()), (401, "unauthorized"));
}

#[tokio::test]
async fn studio_gets_speech() {
    let fake = single();
    let app = serve(&fake, &[]);
    let answer = speak(&app, &sentence()).await;
    assert_eq!((answer.status, &answer.body[..]), (200, &b"audio"[..]));
    assert_eq!((answer.header("content-type"), answer.header("cache-control")), ("audio/mpeg", "no-store"));
    // Spaces go, and decomposed letters become the composed ones that models expect.
    let spoken =
        with(json!({"response_format": "wav", "input": "  Vie\u{323}\u{302}t Nam  ", "voice": " vi-vais "}));
    assert_eq!(speak(&app, &spoken).await.header("content-type"), "audio/wav");
    let plain = json!({"voice": "vi-vais", "input": "a"});
    assert_eq!(speak(&app, &plain).await.status, 200);
    let calls =
        ["Xin chào!|vi-vais|audio/mpeg|1.15", "Việt Nam|vi-vais|audio/wav|1.15", "a|vi-vais|audio/mpeg|1"];
    assert_eq!(fake.calls(), calls);
}

#[tokio::test]
async fn invalid_speech_requests_are_not_quoted() {
    let fake = single();
    let app = serve(&fake, &[]);
    for changes in [
        json!({"voice": "unknown"}),
        json!({"voice": "sensitive".repeat(9)}),
        json!({"input": "   "}),
        json!({"input": "\u{0}secret"}),
        json!({"input": "."}),
        json!({"input": 5}),
        json!({"input": "sensitive".repeat(500)}),
        json!({"speed": 0}),
        json!({"speed": true}),
        json!({"speed": 2.1}),
        json!({"speed": "1"}),
        json!({"model": "other"}),
        json!({"instructions": "sensitive"}),
        json!({"response_format": "flac"}),
    ] {
        let answer = speak(&app, &with(changes.clone())).await;
        assert_eq!(answer.status, 422, "{changes}");
        assert!(!answer.text().contains("sensitive") && !answer.text().contains("secret"));
    }
    let untyped = send(&app, ask(Method::POST, TTS).body(sentence().to_string().into()).unwrap()).await;
    assert_eq!(untyped.status, 422);
    let longest = speak(&app, &with(json!({"input": "ă".repeat(4000)}))).await;
    assert_eq!(longest.status, 200);
    assert_eq!(fake.calls().len(), 1);
}

#[tokio::test]
async fn body_sizes_are_limited() {
    let app = serve(&single(), &[]);
    let long = send(&app, ask(Method::POST, TTS).body(vec![b'x'; 65_537].into()).unwrap()).await;
    assert_eq!((long.status, long.code().as_str()), (413, "request_too_large"));
    let file = vec![b'x'; api::MAX_UPLOAD + 1];
    assert_eq!(post_form(&app, form(Some(&file), &[])).await.status, 413);
    assert_eq!(post_form(&app, form(Some(&file[1..]), &[])).await.status, 200);
    let whole = vec![b'x'; api::MAX_UPLOAD + 65_537];
    assert_eq!(post_form(&app, whole).await.status, 413);
}

#[tokio::test(start_paused = true)]
async fn a_slow_upload_ends() {
    let app = serve(&single(), &[]);
    let (_open, body) = tokio::sync::oneshot::channel::<()>();
    let body = Body::new(http_body_util::StreamBody::new(Endless(body)));
    let answer = send(&app, ask(Method::POST, STT).body(body).unwrap()).await;
    assert_eq!((answer.status, answer.code().as_str()), (408, "upload_timeout"));
}

/// A body that never sends anything.
struct Endless(#[expect(dead_code)] tokio::sync::oneshot::Receiver<()>);

impl futures_core::Stream for Endless {
    type Item = std::result::Result<http_body::Frame<Bytes>, std::convert::Infallible>;

    fn poll_next(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context,
    ) -> std::task::Poll<Option<Self::Item>> {
        std::task::Poll::Pending
    }
}

#[tokio::test]
async fn dhcb_gets_transcripts() {
    let fake = single();
    let app = serve(&fake, &[]);
    let answer = hear(&app, &[("model", TURBO), ("language", "vi"), ("response_format", "json")]).await;
    assert_eq!((answer.status, answer.json()), (200, json!({"text": "Xin chào"})));
    assert_eq!(answer.header("x-speech-model"), TURBO);
    assert_eq!(hear(&app, &[("model", ""), ("language", ""), ("temperature", "0")]).await.status, 200);
    assert_eq!(fake.calls(), [format!("vi {TURBO}"), "auto whisper-1".into()]);
    let verbose = hear(&app, &[("language", "en"), ("response_format", "verbose_json")]).await.json();
    let segments = json!([{"id": 0, "start": 0.04, "end": 60.01, "text": "Xin chào"}]);
    let whole =
        json!({"text": "Xin chào", "language": "en", "duration": 61.0, "segments": segments, "words": []});
    assert_eq!(verbose, whole);
    for (format, start) in [
        ("srt", "1\n00:00:00,040 --> 00:01:00,010\n"),
        ("vtt", "WEBVTT\n\n1\n00:00:00.040 --> 00:01:00.010\n"),
        ("text", "Xin chào"),
    ] {
        assert!(hear(&app, &[("response_format", format)]).await.text().starts_with(start));
    }
}

/// Leaving a field out, an empty value, zero and null are four different things.
#[tokio::test]
async fn absent_empty_and_zero_differ() {
    let app = serve(&single(), &[]);
    let status = async |body: Value| speak(&app, &body).await.status;
    let mut bare = sentence();
    bare.as_object_mut().unwrap().retain(|name, _| ["input", "voice"].contains(&name.as_str()));
    assert_eq!(status(bare).await, 200);
    for field in ["model", "input", "voice", "speed", "response_format"] {
        for value in [Value::Null, json!(""), json!(0), json!([])] {
            assert_eq!(status(with(json!({field: value}))).await, 422, "{field}={value}");
        }
    }
    // Empty form fields count as absent, as the contract says. Zero is a value, and a wrong one.
    for field in ["model", "language", "response_format"] {
        assert_eq!(hear(&app, &[(field, "")]).await.status, 200, "{field}");
        assert_eq!(hear(&app, &[(field, "0")]).await.status, 422, "{field}");
    }
}

/// Vietnamese and an emoji of two code points reach the model unchanged.
#[tokio::test]
async fn text_stays_utf8() {
    let fake = single();
    let app = serve(&fake, &[]);
    assert_eq!(speak(&app, &with(json!({"input": "Tiếng Việt 🇻🇳"}))).await.status, 200);
    assert!(fake.calls()[0].contains("Tiếng Việt 🇻🇳"), "{:?}", fake.calls());
}

#[tokio::test]
async fn malformed_uploads_are_refused() {
    let fake = single();
    let app = serve(&fake, &[]);
    for field in [("language", "fr"), ("model", "../../bad"), ("response_format", "xml")] {
        assert_eq!(hear(&app, &[field]).await.code(), "invalid_request", "{field:?}");
    }
    assert_eq!(post_form(&app, form(None, &[("language", "vi")])).await.status, 422);
    assert_eq!(post_form(&app, form(None, &[("file", "text, not a file")])).await.status, 422);
    assert_eq!(post_form(&app, b"no boundary here".to_vec()).await.status, 400);
    let open = ask(Method::POST, STT).header("content-type", "multipart/form-data");
    assert_eq!(send(&app, open.body(Body::empty()).unwrap()).await.status, 400);
    assert_eq!(send(&app, ask(Method::POST, STT).body("x".into()).unwrap()).await.status, 422);
    assert!(fake.calls().is_empty());
}

#[tokio::test]
async fn truncated_fields_never_reach_the_engine() {
    let fake = single();
    let app = serve(&fake, &[]);
    for name in ["file", "model", "language", "response_format"] {
        let mut body = form(None, &[(name, "partial")]);
        body.truncate(body.len() - format!("\r\n--{BOUNDARY}--\r\n").len());
        assert_eq!(post_form(&app, body).await.status, 400, "{name}");
    }
    assert!(fake.calls().is_empty());
}

#[tokio::test]
async fn no_recognizer_means_no_default_model() {
    let fake = Fake::new(&[], &["voice"]);
    let answer = hear(&serve(&fake, &[]), &[]).await;
    assert_eq!((answer.status, answer.code().as_str()), (503, "transcription_failed"));
    assert!(fake.calls().is_empty());
}

#[tokio::test]
async fn a_full_transcription_slot_refuses_new_uploads() {
    let fake = single();
    let app = serve(&fake, &[("SPEECH_QUEUE", "0")]);
    fake.hold(true);
    let slow = tokio::spawn({
        let app = app.clone();
        async move { hear(&app, &[]).await }
    });
    fake.started.acquire().await.unwrap().forget();
    let refused = post_form(&app, Vec::new()).await;
    fake.hold(false);
    assert_eq!(slow.await.unwrap().status, 200);
    assert_eq!((refused.status, refused.code().as_str()), (429, "engine_busy"));
}

#[tokio::test]
async fn model_errors_stay_private() {
    let fake = single();
    let app = serve(&fake, &[]);
    for (error, status, code) in [
        (Error::InvalidAudio, 400, "invalid_audio"),
        (Error::TooLong, 413, "audio_too_long"),
        (Error::Failed("inner detail"), 503, "transcription_failed"),
    ] {
        fake.fail("whisper-1", error);
        let answer = hear(&app, &[]).await;
        assert_eq!((answer.status, answer.code().as_str()), (status, code));
        assert!(!answer.text().contains("inner detail"));
        // The log has the detail that the caller does not get.
        if status == 503 {
            let lines = logged(answer.header("x-request-id"));
            assert_eq!(lines[0]["exception.message"], "inner detail");
            assert_eq!(lines[0]["exception.causes"], json!([]));
            assert!(lines[0]["exception.stacktrace"].as_str().unwrap().contains("log_failure"));
        }
    }
    for (error, status, code) in [
        (Error::Upstream("inner detail"), 502, "voice_unavailable"),
        (Error::TooLong, 413, "audio_too_long"),
        (Error::Failed("inner detail"), 503, "synthesis_failed"),
    ] {
        fake.fail("speak", error);
        let answer = speak(&app, &sentence()).await;
        assert_eq!((answer.status, answer.code().as_str()), (status, code));
        assert!(!answer.text().contains("inner detail"));
    }
}

#[tokio::test]
async fn a_panic_is_hidden_and_logged() {
    let previous = std::panic::take_hook();
    telemetry::install_panic_hook();
    let app = serve(&single(), &[]);
    let request =
        ask(Method::POST, TTS).header("content-type", "application/json").header("x-request-id", "p-1");
    let body = with(json!({"input": "panic"})).to_string();
    let answer = send(&app, request.body(body.into()).unwrap()).await;
    std::panic::set_hook(previous);
    assert_eq!((answer.status, answer.code().as_str()), (500, "internal_error"));
    let lines = logged("p-1");
    assert_eq!(lines[0]["exception.type"], "panic");
    assert!(lines[0]["exception.location"].as_str().unwrap().starts_with("tests/contract.rs:"));
    assert_eq!((&lines[1]["message"], &lines[1]["status"]), (&json!("request"), &json!(500)));
    assert!(!format!("{lines:?}").contains("private words"));
    // The slot is free again.
    assert_eq!(speak(&app, &sentence()).await.status, 200);
}

#[tokio::test]
async fn rejected_requests_stand_out_in_the_log() {
    let app = serve(&single(), &[]);
    let request = |path: &str, key: &str| {
        let build = Request::get(path).header("authorization", format!("Bearer {key}"));
        build.header("x-request-id", "levels").body(Body::empty()).unwrap()
    };
    send(&app, request("/healthz", KEY)).await;
    send(&app, request("/v1/models", KEY)).await;
    send(&app, request("/v1/models?token=hidden", "wrong")).await;
    let lines = logged("levels");
    let levels: Vec<_> =
        lines.iter().map(|line| (&line["status"], line["level"].as_str().unwrap())).collect();
    assert_eq!(levels, [(&json!(200), "INFO"), (&json!(401), "WARNING")]);
    assert!(!format!("{lines:?}").contains("hidden"));
}

#[tokio::test]
async fn trace_identifiers_come_back() {
    let app = serve(&single(), &[]);
    let parent = format!("00-{}-{}-01", "a".repeat(32), "b".repeat(16));
    let request =
        ask(Method::GET, "/missing").header("traceparent", parent).header("x-request-id", "studio-7");
    let answer = send(&app, request.body(Body::empty()).unwrap()).await;
    assert_eq!(
        (answer.header("x-request-id"), &answer.json()["trace_id"]),
        ("studio-7", &json!("a".repeat(32)))
    );
    let request =
        ask(Method::GET, "/missing").header("traceparent", "junk").header("x-request-id", "bad id!");
    assert_eq!(send(&app, request.body(Body::empty()).unwrap()).await.header("x-request-id").len(), 32);
}

#[tokio::test]
async fn the_quota_counts_before_the_key_and_spares_health() {
    let app = serve(&single(), &[("SPEECH_RATE_PER_MINUTE", "2")]);
    let bare = || Request::get("/v1/models").body(Body::empty()).unwrap();
    assert_eq!([send(&app, bare()).await.status, send(&app, bare()).await.status], [401, 401]);
    let blocked = get(&app, "/v1/models").await;
    assert_eq!((blocked.status, blocked.code().as_str()), (429, "rate_limited"));
    assert!((1..=60).contains(&blocked.header("retry-after").parse::<u64>().unwrap()));
    assert_eq!(get(&app, "/healthz").await.status, 200);
}

#[tokio::test]
async fn a_busy_voice_does_not_stop_transcripts() {
    let fake = single();
    let app = serve(&fake, &[("SPEECH_QUEUE", "0")]);
    fake.hold(true);
    let first = tokio::spawn({
        let app = app.clone();
        async move { speak(&app, &sentence()).await }
    });
    fake.started.acquire().await.unwrap().forget();
    let second = speak(&app, &sentence()).await;
    assert_eq!((second.status, second.code().as_str()), (429, "engine_busy"));
    assert!(second.header("retry-after").parse::<u64>().unwrap() >= 1);
    let other = tokio::spawn({
        let app = app.clone();
        async move { hear(&app, &[]).await }
    });
    fake.started.acquire().await.unwrap().forget();
    fake.hold(false);
    assert_eq!((first.await.unwrap().status, other.await.unwrap().status), (200, 200));
    assert_eq!(speak(&app, &sentence()).await.status, 200);
}

#[tokio::test]
async fn parallel_calls_run_together() {
    let fake = dual();
    fake.width.store(2, Relaxed);
    let app = serve(&fake, &[("SPEECH_PARALLEL", "2"), ("SPEECH_QUEUE", "0")]);
    fake.hold(true);
    let voice = json!({"voice": "dl-bich-tinh"});
    let calls: Vec<_> = (0..2)
        .map(|_| {
            let (app, body) = (app.clone(), with(voice.clone()));
            tokio::spawn(async move { speak(&app, &body).await.status })
        })
        .collect();
    // Both are inside the model before the first one ends.
    fake.started.acquire_many(2).await.unwrap().forget();
    assert_eq!(speak(&app, &with(voice)).await.status, 429);
    fake.hold(false);
    for call in calls {
        assert_eq!(call.await.unwrap(), 200);
    }
}

#[tokio::test]
async fn a_caller_who_hangs_up_does_not_free_a_running_model() {
    let fake = single();
    let app = serve(&fake, &[("SPEECH_QUEUE", "0")]);
    fake.hold(true);
    let caller = tokio::spawn({
        let app = app.clone();
        async move { speak(&app, &sentence()).await }
    });
    fake.started.acquire().await.unwrap().forget();
    caller.abort();
    assert!(caller.await.is_err());
    assert_eq!(speak(&app, &sentence()).await.status, 429);
    fake.hold(false);
    while speak(&app, &sentence()).await.status != 200 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test]
async fn an_unavailable_model_is_never_replaced_silently() {
    let app = serve(&single(), &[]);
    for name in ["whisper-local", "tinyasr"] {
        assert_eq!(hear(&app, &[("model", name), ("language", "vi")]).await.code(), "model_not_enabled");
    }
    let fake = Fake::new(&["tinyasr"], &["vi-vais"]);
    let app = serve(&fake, &[]);
    assert_eq!(hear(&app, &[]).await.status, 200);
    assert_eq!(hear(&app, &[("model", "zipformer-vi")]).await.status, 422, "a removed model");
    for name in ["whisper-1", TURBO, "whisper-local"] {
        assert_eq!(hear(&app, &[("model", name)]).await.code(), "model_not_enabled");
    }
    assert_eq!(fake.calls(), ["auto tinyasr"]);
    assert_eq!(speak(&app, &with(json!({"voice": "af_heart"}))).await.code(), "unknown_voice");
}

#[tokio::test]
async fn the_language_picks_the_model() {
    let fake = dual();
    let app = serve(&fake, &[]);
    type Case<'a> = (&'a [(&'a str, &'a str)], &'a [u8], &'a [&'a str]);
    let cases: [Case; 7] = [
        (&[("language", "en")], b"en", &["en whisper-1"]),
        (&[("language", "vi")], b"vi", &["vi tinyasr"]),
        (&[], b"en", &["identify", "en whisper-1"]),
        (&[], b"vi", &["identify", "vi tinyasr"]),
        (&[("language", "en"), ("model", "tinyasr")], b"en", &["en tinyasr"]),
        (&[("language", "vi"), ("model", "whisper-1")], b"vi", &["vi whisper-1"]),
        (&[("model", "tinyasr")], b"en", &["auto tinyasr"]),
    ];
    for (fields, data, calls) in cases {
        assert_eq!(post_form(&app, form(Some(data), fields)).await.status, 200);
        assert_eq!(fake.calls(), calls);
    }
}

#[tokio::test]
async fn vietnamese_does_not_wait_for_whisper() {
    let fake = dual();
    let app = serve(&fake, &[("SPEECH_QUEUE", "0")]);
    fake.hold(true);
    let slow = tokio::spawn({
        let app = app.clone();
        async move { hear(&app, &[("language", "en")]).await }
    });
    fake.started.acquire().await.unwrap().forget();
    let quick = hear(&app, &[("language", "vi")]).await;
    assert_eq!((quick.status, quick.header("x-speech-model")), (200, "tinyasr"));
    fake.hold(false);
    assert_eq!(slow.await.unwrap().header("x-speech-model"), "whisper-1");

    // While Whisper is busy, English falls back, unless the caller insists on Whisper.
    fake.hold(true);
    let slow = tokio::spawn({
        let app = app.clone();
        async move { hear(&app, &[("language", "en")]).await }
    });
    fake.started.acquire().await.unwrap().forget();
    let other = hear(&app, &[("language", "en")]).await;
    assert_eq!((other.status, other.header("x-speech-model")), (200, "tinyasr"));
    let named = hear(&app, &[("model", "whisper-1")]).await;
    assert_eq!((named.status, named.code().as_str()), (429, "engine_busy"));
    fake.hold(false);
    assert_eq!(slow.await.unwrap().status, 200);
    assert_eq!(hear(&app, &[("model", "whisper-1")]).await.status, 200);
}

#[tokio::test]
async fn the_second_model_takes_over() {
    let broken = Error::Failed("inner detail");
    for (name, fields, instead) in [
        ("whisper-1", &[("language", "en")][..], "tinyasr"),
        ("tinyasr", &[("language", "vi")][..], "whisper-1"),
        ("identify", &[][..], "whisper-1"),
    ] {
        let fake = dual();
        let app = serve(&fake, &[]);
        fake.fail(name, broken);
        let answer = hear(&app, fields).await;
        assert_eq!((answer.status, answer.header("x-speech-model")), (200, instead), "{name}");
        let lines = logged(answer.header("x-request-id"));
        assert!(lines[0]["message"].as_str().unwrap().contains("failure"));
        fake.fail("whisper-1", broken);
        fake.fail("tinyasr", broken);
        let failed = hear(&app, fields).await;
        assert_eq!((failed.status, failed.code().as_str()), (503, "transcription_failed"));
    }
}

#[tokio::test]
async fn a_named_model_never_falls_back() {
    let fake = dual();
    let app = serve(&fake, &[]);
    fake.fail("whisper-1", Error::Failed("x"));
    assert_eq!(hear(&app, &[("model", "whisper-1")]).await.status, 503);
    assert_eq!(fake.calls(), ["auto whisper-1"]);
}

#[tokio::test]
async fn bad_audio_is_not_tried_twice() {
    let fake = dual();
    let app = serve(&fake, &[]);
    fake.fail("whisper-1", Error::InvalidAudio);
    assert_eq!(hear(&app, &[("language", "en")]).await.status, 400);
    assert_eq!(fake.calls(), ["en whisper-1"]);
}

/// `Fake` panics when one model gets two calls at once.
#[tokio::test(flavor = "multi_thread")]
async fn each_model_runs_one_request_at_a_time() {
    let app = serve(&dual(), &[]);
    let calls: Vec<_> = (0..8)
        .map(|i| {
            let app = app.clone();
            tokio::spawn(
                async move { hear(&app, &[("language", if i % 2 == 0 { "vi" } else { "en" })]).await },
            )
        })
        .collect();
    for call in calls {
        assert_eq!(call.await.unwrap().status, StatusCode::OK);
    }
}

#[tokio::test]
async fn trailers_after_the_body_are_ignored() {
    let app = serve(&single(), &[]);
    let frames = [
        Ok(http_body::Frame::data(Bytes::from(form(Some(b"en"), &[])))),
        Ok(http_body::Frame::trailers(HeaderMap::new())),
    ];
    let body = http_body_util::StreamBody::new(Frames(frames.into_iter().collect()));
    let kind = format!("multipart/form-data; boundary={BOUNDARY}");
    let request = ask(Method::POST, STT).header("content-type", kind).body(Body::new(body)).unwrap();
    assert_eq!(send(&app, request).await.status, 200);
}

#[tokio::test]
async fn any_json_media_type_is_read() {
    let app = serve(&single(), &[]);
    let voice = "vi-vais";
    let body = json!({"model": "tts-1", "input": "Chào", "voice": voice}).to_string();
    for (kind, status) in [("application/vnd.x+json", 200), ("application/xml", 422), ("text/x+json", 422)] {
        let request = ask(Method::POST, TTS).header("content-type", kind).body(Body::from(body.clone()));
        assert_eq!(send(&app, request.unwrap()).await.status, status, "{kind}");
    }
}

#[tokio::test]
async fn a_broken_upload_is_refused() {
    let app = serve(&single(), &[]);
    let frames = Frames([Err(std::io::Error::other("connection reset"))].into_iter().collect());
    let body = Body::new(http_body_util::StreamBody::new(frames));
    let answer = send(&app, ask(Method::POST, STT).body(body).unwrap()).await;
    assert_eq!((answer.status, answer.code().as_str()), (400, "invalid_request"));
}

type Frame = std::io::Result<http_body::Frame<Bytes>>;

struct Frames(std::collections::VecDeque<Frame>);

impl futures_core::Stream for Frames {
    type Item = Frame;

    fn poll_next(
        mut self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context,
    ) -> std::task::Poll<Option<Self::Item>> {
        std::task::Poll::Ready(self.0.pop_front())
    }
}
