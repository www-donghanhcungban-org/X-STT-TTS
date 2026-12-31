//! Server-to-server subset of the OpenAI audio endpoints.

use std::collections::HashMap;
use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::Response;
use http_body_util::BodyExt;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use subtle::ConstantTimeEq;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use unicode_normalization::UnicodeNormalization;

use crate::audio::Format;
use crate::config::{Profile, Secret, Settings};
use crate::engine::{Language, Speech, Transcript};
use crate::error::Error;
use crate::telemetry::{self, Level, Trace};

pub const MAX_UPLOAD: usize = 10 * 1024 * 1024;
pub const STT: &str = "/v1/audio/transcriptions";
pub const TTS: &str = "/v1/audio/speech";
pub const PROBLEM: &str = "application/problem+json";
/// The contract. `tests/contract.rs` compares it with the code.
pub const OPENAPI: &str = include_str!("../docs/openapi.json");
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(20);
const TTS_MODEL: &str = "x-tts";
/// Names a caller may send, and the fixed text logged when that model fails.
pub const STT_FAILED: [(&str, &str); 4] = [
    ("whisper-large-v3-turbo", "STT failure in whisper"),
    ("whisper-1", "STT failure in whisper"),
    ("whisper-local", "STT failure in whisper"),
    ("tinyasr", "STT failure in tinyasr"),
];

/// Fixed one-minute window per client address, counted before the key is checked.
struct Quota {
    limit: u32,
    started: Instant,
    used: HashMap<Option<IpAddr>, u32>,
}

impl Quota {
    fn new(limit: u32, now: Instant) -> Self {
        Self { limit, started: now, used: HashMap::new() }
    }

    /// Seconds until the next request may pass. `None` admits this one.
    fn wait(&mut self, client: Option<IpAddr>, now: Instant) -> Option<u64> {
        const WINDOW: f64 = 60.0;
        let mut elapsed = now.duration_since(self.started).as_secs_f64();
        if elapsed >= WINDOW {
            (self.started, elapsed) = (now, 0.0);
            self.used.clear();
        }
        let count = self.used.entry(client).or_default();
        if *count >= self.limit {
            return Some((WINDOW - elapsed).round().max(1.0) as u64);
        }
        *count += 1;
        None
    }
}

/// A few running calls (one by default, see `SPEECH_PARALLEL`), plus a short first-come queue in front of them.
struct Slot {
    running: Arc<Semaphore>,
    waiting: AtomicUsize,
    depth: usize,
    patience: Duration,
}

impl Slot {
    fn new(width: usize, depth: usize, seconds: u64) -> Self {
        Self {
            running: Arc::new(Semaphore::new(width)),
            waiting: AtomicUsize::new(0),
            depth,
            patience: Duration::from_secs(seconds),
        }
    }

    async fn acquire(&self) -> Option<OwnedSemaphorePermit> {
        /// Also counts down when the caller disconnects while waiting.
        struct Waiter<'a>(&'a AtomicUsize);
        impl Drop for Waiter<'_> {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::Relaxed);
            }
        }
        if let Ok(permit) = self.running.clone().try_acquire_owned() {
            return Some(permit);
        }
        let ahead = self.waiting.fetch_add(1, Ordering::Relaxed);
        let _waiter = Waiter(&self.waiting);
        if ahead >= self.depth {
            return None;
        }
        let turn = tokio::time::timeout(self.patience, self.running.clone().acquire_owned());
        turn.await.ok()?.ok()
    }
}

/// One queue per STT model, so a slow Whisper call never holds up TinyASR.
struct Lanes {
    tinyasr: Slot,
    whisper: Slot,
}

struct App {
    engine: Arc<dyn Speech>,
    token: Vec<u8>,
    quota: Mutex<Quota>,
    /// The request body is read before its language is known, so this admits enough to fill every queue.
    stt: Slot,
    tts: Slot,
    lanes: Option<Lanes>,
}

pub fn router(engine: Arc<dyn Speech>, settings: &Settings, key: &Secret) -> Router {
    let (depth, seconds) = (settings.queue, settings.queue_seconds);
    // Whisper, Kokoro and VAIS take one call at a time.
    let hearing = if settings.profile == Profile::Bilingual { 1 } else { settings.parallel };
    let speaking = if settings.profile == Profile::Compact { settings.parallel } else { 1 };
    let lanes = settings.whisper_for_english.then(|| Lanes {
        tinyasr: Slot::new(hearing, depth, seconds),
        whisper: Slot::new(1, depth, seconds),
    });
    let app = App {
        engine,
        token: format!("Bearer {}", key.expose()).into_bytes(),
        quota: Mutex::new(Quota::new(settings.rate_per_minute, Instant::now())),
        stt: match lanes {
            Some(_) => Slot::new(hearing + 1 + 2 * depth, 0, seconds),
            None => Slot::new(hearing, depth, seconds),
        },
        tts: Slot::new(speaking, depth, seconds),
        lanes,
    };
    Router::new().fallback(entry).with_state(Arc::new(app))
}

/// Writes the one line per request, also when the caller hangs up before the answer.
struct RequestLog {
    trace: Trace,
    method: Method,
    route: String,
    started: Instant,
    status: u16,
}

/// Logged when nobody was left to receive an answer. The number comes from nginx.
const CLOSED: u16 = 499;

impl Drop for RequestLog {
    fn drop(&mut self) {
        if matches!(self.route.as_str(), "/healthz" | "/readyz") {
            return;
        }
        let level = match self.status {
            500.. => Level::Error,
            400.. => Level::Warning,
            _ => Level::Info,
        };
        let fields = json!({
            "event": "http.request",
            "method": self.method.as_str(),
            "route": self.route,
            "status": self.status,
            "duration_ms": self.started.elapsed().as_millis() as u64,
        });
        telemetry::log(level, "request", Some(&self.trace), fields);
    }
}

fn begin(headers: &HeaderMap) -> Trace {
    let text = |name| headers.get(name).and_then(|value| value.to_str().ok()).unwrap_or("");
    Trace::begin(text("x-request-id"), text("traceparent"))
}

async fn entry(State(app): State<Arc<App>>, request: Request) -> Response {
    let trace = begin(request.headers());
    let mut log = RequestLog {
        trace: trace.clone(),
        method: request.method().clone(),
        route: request.uri().path().chars().take(200).collect(),
        started: Instant::now(),
        status: CLOSED,
    };
    let mut response = match app.route(request, &trace).await {
        Ok(response) => response,
        Err(refusal) => refusal.response(&trace),
    };
    log.status = response.status().as_u16();
    let id = HeaderValue::from_str(&trace.request_id).expect("identifiers are plain ASCII");
    response.headers_mut().insert("x-request-id", id);
    response
}

/// An error answer in the making.
#[derive(Debug, PartialEq, Eq)]
struct Refusal {
    status: u16,
    code: &'static str,
    retry_after: u64,
    allow: Option<&'static str>,
}

fn refuse(status: u16, code: &'static str) -> Refusal {
    Refusal { status, code, retry_after: 2, allow: None }
}

fn title(status: u16) -> &'static str {
    match status {
        400 => "Bad request",
        401 => "Unauthorized",
        404 => "Not found",
        405 => "Method not allowed",
        408 => "Request timeout",
        413 => "Content too large",
        422 => "Unprocessable content",
        429 => "Too many requests",
        502 => "Bad gateway",
        503 => "Service unavailable",
        _ => "Internal server error",
    }
}

impl Refusal {
    /// RFC 9457 details. `error` repeats the code in the shape OpenAI clients read.
    fn response(&self, trace: &Trace) -> Response {
        let message = self.code.replace('_', " ");
        let body = json!({
            "type": format!("urn:xspeech:error:{}", self.code),
            "title": title(self.status),
            "status": self.status,
            "detail": message,
            "request_id": trace.request_id,
            "trace_id": trace.trace_id,
            "error": {"code": self.code, "message": message},
        });
        let mut response = answer(PROBLEM, body.to_string());
        *response.status_mut() = StatusCode::from_u16(self.status).expect("statuses are constants");
        let headers = response.headers_mut();
        match self.status {
            401 => drop(headers.insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"))),
            429 => drop(headers.insert(header::RETRY_AFTER, self.retry_after.into())),
            _ => {}
        }
        if let Some(methods) = self.allow {
            headers.insert(header::ALLOW, HeaderValue::from_static(methods));
        }
        response
    }
}

/// Speech and transcripts are private, so nothing here may be cached.
fn answer(kind: &'static str, body: impl Into<Body>) -> Response {
    let mut response = Response::new(body.into());
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn json_answer(body: &Value) -> Response {
    answer("application/json", body.to_string())
}

/// Run a model call on a blocking thread. A panic continues in the calling task.
async fn blocking<T: Send + 'static>(trace: &Trace, work: impl FnOnce() -> T + Send + 'static) -> T {
    let trace = trace.clone();
    match tokio::task::spawn_blocking(move || trace.scope(work)).await {
        Ok(result) => result,
        Err(failure) => std::panic::resume_unwind(failure.into_panic()),
    }
}

/// Finish the work even when the caller hangs up: a model stays busy until its call returns,
/// so its slot must stay taken as long.
async fn detached<F>(work: F) -> Result<Response, Refusal>
where
    F: Future<Output = Result<Response, Refusal>> + Send + 'static,
{
    // The panic hook has already logged the place.
    tokio::spawn(work).await.unwrap_or_else(|_| Err(refuse(500, "internal_error")))
}

fn log_failure(level: Level, message: &str, trace: &Trace, error: Error) {
    let mut fields = telemetry::exception(error.kind(), &error);
    fields["error"] = error.to_string().into();
    // Callers cause these two in numbers. A stack would cost time and say nothing.
    if !matches!(error, Error::Busy | Error::InvalidAudio) {
        fields["exception.stacktrace"] = telemetry::stack().into();
    }
    telemetry::log(level, message, Some(trace), fields);
}

impl App {
    async fn route(self: Arc<Self>, request: Request, trace: &Trace) -> Result<Response, Refusal> {
        let path = request.uri().path();
        let allowed = match path {
            "/healthz" | "/readyz" | "/openapi.json" | "/v1/models" | "/v1/audio/voices" => Some("GET"),
            STT | TTS => Some("POST"),
            _ => None,
        };
        let public = matches!(path, "/healthz" | "/readyz");
        if !public {
            self.admit(&request)?;
        }
        let Some(method) = allowed else {
            return Err(refuse(404, "not_found"));
        };
        if request.method().as_str() != method {
            return Err(Refusal { allow: Some(method), ..refuse(405, "method_not_allowed") });
        }
        match path {
            "/healthz" => Ok(json_answer(&json!({"status": "ok"}))),
            // The models load before the port opens.
            "/readyz" => Ok(json_answer(&json!({"status": "ready"}))),
            "/openapi.json" => Ok(answer("application/json", OPENAPI)),
            "/v1/models" => Ok(self.models()),
            "/v1/audio/voices" => Ok(json_answer(&json!({"voices": self.engine.voices()}))),
            TTS => {
                let permit = self.tts.acquire().await.ok_or(refuse(429, "engine_busy"))?;
                let (headers, body) = receive(request, 65_536).await?;
                let trace = trace.clone();
                detached(async move {
                    let _permit = permit;
                    self.speech(&headers, &body, &trace).await
                })
                .await
            }
            _ => {
                let permit = self.stt.acquire().await.ok_or(refuse(429, "engine_busy"))?;
                let (headers, body) = receive(request, MAX_UPLOAD + 65_536).await?;
                let trace = trace.clone();
                detached(async move {
                    let _permit = permit;
                    self.transcriptions(&headers, body, &trace).await
                })
                .await
            }
        }
    }

    /// The quota comes first, so guessing keys is limited too.
    fn admit(&self, request: &Request) -> Result<(), Refusal> {
        let client = request.extensions().get::<ConnectInfo<SocketAddr>>().map(|info| info.0.ip());
        let mut quota = self.quota.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(retry_after) = quota.wait(client, Instant::now()) {
            return Err(Refusal { retry_after, ..refuse(429, "rate_limited") });
        }
        let sent = request.headers().get(header::AUTHORIZATION).map_or(&b""[..], HeaderValue::as_bytes);
        if sent.ct_eq(&self.token).into() { Ok(()) } else { Err(refuse(401, "unauthorized")) }
    }

    fn models(&self) -> Response {
        let names = self.engine.stt_models().iter().copied().chain([TTS_MODEL]);
        let data: Vec<_> =
            names.map(|name| json!({"id": name, "object": "model", "owned_by": "local"})).collect();
        json_answer(&json!({"object": "list", "data": data}))
    }

    async fn speech(&self, headers: &HeaderMap, body: &[u8], trace: &Trace) -> Result<Response, Refusal> {
        let ask = SpeechRequest::read(headers, body).ok_or(refuse(422, "invalid_request"))?;
        if !self.engine.voices().contains(&ask.voice) {
            return Err(refuse(422, "unknown_voice"));
        }
        let (engine, format) = (self.engine.clone(), ask.response_format);
        let made = blocking(trace, move || engine.speak(&ask.input, &ask.voice, format, ask.speed)).await;
        made.map(|data| answer(format.mime(), data)).map_err(|error| {
            log_failure(Level::Error, "TTS failure", trace, error);
            match error {
                Error::TooLong => refuse(413, "audio_too_long"),
                Error::Upstream(_) => refuse(502, "voice_unavailable"),
                _ => refuse(503, "synthesis_failed"),
            }
        })
    }

    async fn transcriptions(
        &self,
        headers: &HeaderMap,
        body: Bytes,
        trace: &Trace,
    ) -> Result<Response, Refusal> {
        let ask = Recording::read(headers, body).await?;
        let models = self.engine.stt_models();
        let has_whisper = models.iter().any(|name| name.starts_with("whisper-"));
        let mut language = ask.language;
        let name = match ask.model {
            Some(name) => name,
            None if has_whisper => "whisper-1",
            None => models.first().ok_or(refuse(503, "transcription_failed"))?,
        };
        let enabled = if name == "whisper-1" { has_whisper } else { models.contains(&name) };
        if !enabled {
            return Err(refuse(422, "model_not_enabled"));
        }
        let mut order = vec![name];
        if ask.model.is_none() && has_whisper && models.contains(&"tinyasr") {
            // Both models are loaded and the caller named none: the language decides,
            // and the other model takes over when the first one fails or stays busy.
            order = vec!["whisper-1", "tinyasr"];
            if language == Language::Auto {
                let (engine, data) = (self.engine.clone(), ask.file.clone());
                match self.lane("tinyasr", trace, move || engine.identify(&data)).await {
                    Ok(found) => language = found,
                    Err(error) => log_failure(Level::Warning, "Language detection failure", trace, error),
                }
            }
            if language == Language::Vi {
                order.reverse();
            }
        }
        let mut last = Error::Busy;
        for name in order {
            let (engine, data) = (self.engine.clone(), ask.file.clone());
            match self.lane(name, trace, move || engine.transcribe(&data, language, name)).await {
                Ok(result) => {
                    let mut response = ask.format.render(&result);
                    response.headers_mut().insert("x-speech-model", HeaderValue::from_static(name));
                    return Ok(response);
                }
                Err(Error::TooLong) => return Err(refuse(413, "audio_too_long")),
                Err(Error::InvalidAudio) => return Err(refuse(400, "invalid_audio")),
                Err(error) => {
                    let text = STT_FAILED.iter().find(|(known, _)| *known == name);
                    log_failure(Level::Error, text.map_or("STT failure", |(_, text)| text), trace, error);
                    last = error;
                }
            }
        }
        Err(match last {
            Error::Busy => refuse(429, "engine_busy"),
            _ => refuse(503, "transcription_failed"),
        })
    }

    /// Wait for the model's turn, then run. With one model, the entrance already admits a single request.
    async fn lane<T: Send + 'static>(
        &self,
        name: &str,
        trace: &Trace,
        work: impl FnOnce() -> crate::error::Result<T> + Send + 'static,
    ) -> crate::error::Result<T> {
        let _turn = match &self.lanes {
            None => None,
            Some(lanes) => {
                let slot = if name == "tinyasr" { &lanes.tinyasr } else { &lanes.whisper };
                Some(slot.acquire().await.ok_or(Error::Busy)?)
            }
        };
        blocking(trace, work).await
    }
}

/// Read at most `limit` real bytes, whatever the headers claim.
async fn receive(request: Request, limit: usize) -> Result<(HeaderMap, Bytes), Refusal> {
    let (parts, mut body) = request.into_parts();
    let read = async {
        let mut data = Vec::new();
        while let Some(frame) = body.frame().await {
            let frame = frame.map_err(|_| refuse(400, "invalid_request"))?;
            if let Ok(part) = frame.into_data() {
                if data.len() + part.len() > limit {
                    return Err(refuse(413, "request_too_large"));
                }
                data.extend_from_slice(&part);
            }
        }
        Ok(Bytes::from(data))
    };
    let data = tokio::time::timeout(UPLOAD_TIMEOUT, read).await;
    Ok((parts.headers, data.map_err(|_| refuse(408, "upload_timeout"))??))
}

fn media_type(headers: &HeaderMap) -> String {
    let value = headers.get(header::CONTENT_TYPE).and_then(|value| value.to_str().ok()).unwrap_or("");
    value.split(';').next().unwrap_or("").trim().to_ascii_lowercase()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpeechRequest {
    #[serde(default, rename = "model")]
    _model: SpeechModel,
    input: String,
    voice: String,
    #[serde(default = "normal_speed")]
    speed: f64,
    #[serde(default)]
    response_format: Format,
}

#[derive(Default, Deserialize)]
enum SpeechModel {
    #[default]
    #[serde(rename = "x-tts")]
    XTts,
    #[serde(rename = "tts-1")]
    Tts1,
}

fn normal_speed() -> f64 {
    1.0
}

impl SpeechRequest {
    /// `None` for anything outside the contract. The reason would repeat the caller's input.
    fn read(headers: &HeaderMap, body: &[u8]) -> Option<Self> {
        let kind = media_type(headers);
        if kind != "application/json" && !(kind.starts_with("application/") && kind.ends_with("+json")) {
            return None;
        }
        let mut ask: Self = serde_json::from_slice(body).ok()?;
        let (input, voice) = (ask.input.trim(), ask.voice.trim());
        let length = input.chars().count();
        let valid = (1..=4000).contains(&length)
            && (1..=80).contains(&voice.chars().count())
            && (0.5..=2.0).contains(&ask.speed)
            && input.chars().any(char::is_alphanumeric)
            && !input.chars().any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n'));
        if !valid {
            return None;
        }
        (ask.input, ask.voice) = (input.nfc().collect(), voice.to_owned());
        Some(ask)
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TextFormat {
    #[default]
    Json,
    Text,
    VerboseJson,
    Srt,
    Vtt,
}

impl TextFormat {
    fn render(self, result: &Transcript) -> Response {
        match self {
            Self::Json => json_answer(&json!({"text": result.text})),
            Self::VerboseJson => json_answer(&json!(result)),
            Self::Text => answer("text/plain; charset=utf-8", result.text.clone()),
            Self::Srt => answer("application/x-subrip", subtitles(result, false)),
            Self::Vtt => answer("text/vtt; charset=utf-8", subtitles(result, true)),
        }
    }
}

fn subtitles(result: &Transcript, webvtt: bool) -> String {
    let stamp = |seconds: f64| {
        let ms = (seconds * 1000.0).round() as u64;
        let separator = if webvtt { '.' } else { ',' };
        let (hours, minutes) = (ms / 3_600_000, ms / 60_000 % 60);
        format!("{hours:02}:{minutes:02}:{:02}{separator}{:03}", ms / 1000 % 60, ms % 1000)
    };
    let mut out = String::from(if webvtt { "WEBVTT\n\n" } else { "" });
    for item in &result.segments {
        let (start, end) = (stamp(item.start), stamp(item.end));
        out += &format!("{}\n{start} --> {end}\n{}\n\n", item.id + 1, item.text);
    }
    out
}

/// The multipart form of a transcription request.
struct Recording {
    file: Bytes,
    model: Option<&'static str>,
    language: Language,
    format: TextFormat,
}

/// A form field with a fixed set of values. An empty field counts as absent.
fn choice<T: DeserializeOwned + Default>(value: &str) -> Result<T, Refusal> {
    if value.is_empty() {
        return Ok(T::default());
    }
    serde_json::from_value(value.into()).map_err(|_| refuse(422, "invalid_request"))
}

impl Recording {
    async fn read(headers: &HeaderMap, body: Bytes) -> Result<Self, Refusal> {
        const INVALID: Refusal =
            Refusal { status: 422, code: "invalid_request", retry_after: 0, allow: None };
        let malformed = |_| refuse(400, "invalid_request");
        if media_type(headers) != "multipart/form-data" {
            return Err(INVALID);
        }
        let kind = headers.get(header::CONTENT_TYPE).and_then(|value| value.to_str().ok()).unwrap_or("");
        let boundary = multer::parse_boundary(kind).map_err(malformed)?;
        let mut form = multer::Multipart::with_reader(&body[..], boundary);
        let mut file = None;
        let (mut model, mut language, mut format) = (None, Language::default(), TextFormat::default());
        while let Some(field) = form.next_field().await.map_err(malformed)? {
            match field.name().unwrap_or("") {
                "file" => {
                    let named = field.file_name().is_some();
                    let data = field.bytes().await.map_err(malformed)?;
                    file = named.then_some(data);
                }
                "model" => {
                    let value = field.text().await.map_err(malformed)?;
                    let known = STT_FAILED.iter().find(|(name, _)| *name == value).map(|(name, _)| *name);
                    if known.is_none() && !value.is_empty() {
                        return Err(INVALID);
                    }
                    model = known;
                }
                "language" => language = choice(&field.text().await.map_err(malformed)?)?,
                "response_format" => format = choice(&field.text().await.map_err(malformed)?)?,
                _ => {}
            }
        }
        let file = file.ok_or(INVALID)?;
        if file.len() > MAX_UPLOAD {
            return Err(refuse(413, "request_too_large"));
        }
        Ok(Self { file, model, language, format })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quota_window() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let (a, b) = (Some(IpAddr::from([127, 0, 0, 1])), Some(IpAddr::from([10, 0, 0, 1])));
        let mut quota = Quota::new(2, start);
        assert_eq!([quota.wait(a, at(0)), quota.wait(a, at(0))], [None, None]);
        assert_eq!([quota.wait(a, at(20)), quota.wait(b, at(20))], [Some(40), None]);
        assert_eq!(quota.wait(a, at(59) + Duration::from_millis(900)), Some(1));
        assert_eq!(quota.wait(a, at(60)), None);
        assert_eq!(quota.used, HashMap::from([(a, 1)]));
    }

    #[tokio::test(start_paused = true)]
    async fn queue_is_fair_and_bounded() {
        let slot = Slot::new(1, 2, 1);
        let order = Mutex::new(Vec::new());
        let visit = async |name: &'static str| match slot.acquire().await {
            Some(_permit) => {
                order.lock().unwrap().push(name);
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            None => order.lock().unwrap().push("refused"),
        };
        tokio::join!(visit("a"), visit("b"), visit("c"), visit("d"));
        assert_eq!(*order.lock().unwrap(), ["a", "refused", "b", "c"]);
        let held = slot.acquire().await;
        assert!(held.is_some());
        assert!(slot.acquire().await.is_none(), "waits, then gives up");
        // A caller who hangs up leaves the queue.
        let gave_up = tokio::time::timeout(Duration::from_millis(5), slot.acquire()).await;
        assert!(gave_up.is_err());
        assert_eq!(slot.waiting.load(Ordering::Relaxed), 0);
        drop(held);
        assert!(slot.acquire().await.is_some());
    }

    #[test]
    fn subtitles_use_the_right_separators() {
        let segment = |id, start, end| crate::engine::Segment { id, start, end, text: "Chào".into() };
        let result = Transcript {
            text: String::new(),
            language: "vi".into(),
            duration: 4000.0,
            segments: vec![segment(0, 0.04, 60.01), segment(1, 3661.0, 3662.9996)],
            words: vec![],
        };
        let srt = subtitles(&result, false);
        assert!(
            srt.starts_with("1\n00:00:00,040 --> 00:01:00,010\nChào\n\n2\n01:01:01,000 --> 01:01:03,000\n")
        );
        assert!(subtitles(&result, true).starts_with("WEBVTT\n\n1\n00:00:00.040 --> 00:01:00.010\nChào\n\n"));
    }
}
