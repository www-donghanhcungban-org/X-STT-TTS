//! Explicitly configured self-hosted VieNeu v3 Turbo server, preset voices only.

use std::io::Read;
use std::time::Duration;

use serde_json::json;
use ureq::http::Uri;
use ureq::tls::{RootCerts, TlsConfig};

use crate::audio::MAX_SPEECH_SECONDS;
use crate::config::Secret;
use crate::error::{Error, Result};
use crate::telemetry::Trace;

const VOICES: [(&str, &str); 2] = [("vi-haidang", "Hải Đăng"), ("vi-maianh", "Mai Anh")];
pub const RATE: usize = 48_000;
const MAX_BYTES: usize = 2 * RATE * MAX_SPEECH_SECONDS;

pub struct VieNeu {
    url: String,
    authorization: Secret,
    agent: ureq::Agent,
}

/// TLS checked against the certificates of the operating system.
pub fn tls() -> TlsConfig {
    TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build()
}

impl VieNeu {
    pub fn new(url: &str, key: &Secret) -> Result<Self> {
        Self::with_limits(url, key, Duration::from_secs(60), Duration::from_secs(120))
    }

    fn with_limits(url: &str, key: &Secret, answer: Duration, total: Duration) -> Result<Self> {
        let valid = url.parse::<Uri>().is_ok_and(|uri| {
            matches!(uri.scheme_str(), Some("http" | "https"))
                && uri.host().is_some_and(|host| !host.is_empty())
                && uri.authority().is_some_and(|authority| !authority.as_str().contains('@'))
                && !url.contains(['?', '#'])
        });
        if !valid {
            return Err(Error::Failed("VIENEU_URL must be a plain http or https address"));
        }
        // Text goes to this address only: no proxy from the environment, no redirects.
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_connect(Some(answer))
            .timeout_recv_response(Some(answer))
            .timeout_global(Some(total))
            .tls_config(tls())
            .build()
            .new_agent();
        Ok(Self {
            url: format!("{}/v1/audio/speech", url.trim_end_matches('/')),
            authorization: Secret::new(format!("Bearer {}", key.expose())),
            agent,
        })
    }

    pub fn voices() -> impl Iterator<Item = &'static str> {
        VOICES.iter().map(|(id, _)| *id)
    }

    /// 16-bit PCM at 48 kHz.
    pub fn generate(&self, text: &str, voice: &str) -> Result<Vec<u8>> {
        let (_, name) = VOICES.iter().find(|(id, _)| *id == voice).ok_or(Error::Failed("Voice disabled"))?;
        let body = json!({
            "model": "vieneu-v3-turbo",
            "voice": name,
            "input": text,
            "response_format": "pcm",
            "sample_rate": RATE,
        });
        let mut request = self.agent.post(&self.url).header("Authorization", self.authorization.expose());
        if let Some(trace) = Trace::current() {
            request = request.header("traceparent", trace.traceparent());
        }
        let mut response = request.send_json(body).map_err(|_| Error::Upstream("VieNeu did not answer"))?;
        let kind = response.headers().get("content-type").and_then(|value| value.to_str().ok());
        let kind = kind.and_then(|value| value.split(';').next()).map(str::trim);
        if response.status() != 200 || kind != Some("audio/pcm") {
            return Err(Error::Upstream("VieNeu refused the request"));
        }
        let mut pcm = Vec::new();
        let mut reader = response.body_mut().as_reader().take(MAX_BYTES as u64 + 1);
        reader.read_to_end(&mut pcm).map_err(|_| Error::Upstream("VieNeu stopped answering"))?;
        if pcm.is_empty() || !pcm.len().is_multiple_of(2) || pcm.len() > MAX_BYTES {
            return Err(Error::Upstream("VieNeu sent invalid audio"));
        }
        Ok(pcm)
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::thread::{self, JoinHandle};

    use super::*;

    /// Answers one request and returns its head and body.
    fn serve(answer: &'static [u8], wait: Duration) -> (String, JoinHandle<(String, String)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                reader.read_line(&mut head).unwrap();
            }
            let head = head.to_lowercase();
            let length = head.split_once("content-length: ").map(|(_, rest)| rest);
            let length = length.and_then(|rest| rest.lines().next()?.parse().ok()).unwrap_or(0);
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            thread::sleep(wait);
            let _ = stream.write_all(answer);
            (head, String::from_utf8(body).unwrap())
        });
        (url, server)
    }

    fn client(url: &str) -> VieNeu {
        let limit = Duration::from_millis(400);
        VieNeu::with_limits(url, &Secret::new("inner-key"), limit, limit * 2).unwrap()
    }

    #[test]
    fn sends_the_preset_voice_the_key_and_the_trace() {
        let good = b"HTTP/1.1 200 OK\r\ncontent-type: audio/pcm; rate=48000\r\ncontent-length: 4\r\n\r\nabcd";
        let (url, server) = serve(good, Duration::ZERO);
        let trace = Trace::begin("", "");
        let voice = client(&format!("{url}/"));
        let pcm = trace.clone().scope(|| voice.generate("Chào", "vi-haidang"));
        assert_eq!(pcm.unwrap(), b"abcd");
        let (head, body) = server.join().unwrap();
        assert!(head.starts_with("post /v1/audio/speech ") && head.contains("bearer inner-key"));
        assert!(head.contains(&format!("traceparent: 00-{}", trace.trace_id)));
        assert!(body.contains("Hải Đăng") && body.contains("Chào") && body.contains("48000"));
    }

    #[test]
    fn bad_answers_are_upstream_errors() {
        for answer in [
            &b"HTTP/1.1 500 Oops\r\ncontent-type: audio/pcm\r\ncontent-length: 2\r\n\r\nab"[..],
            b"HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-length: 2\r\n\r\nab",
            b"HTTP/1.1 200 OK\r\ncontent-type: audio/pcm\r\ncontent-length: 3\r\n\r\nabc",
            b"HTTP/1.1 200 OK\r\ncontent-type: audio/pcm\r\ncontent-length: 0\r\n\r\n",
            b"HTTP/1.1 200 OK\r\ncontent-type: audio/pcm\r\ncontent-length: 9\r\n\r\nabc",
            b"HTTP/1.1 302 Found\r\nlocation: http://127.0.0.1:1/\r\ncontent-length: 0\r\n\r\n",
            b"",
        ] {
            let (url, server) = serve(answer, Duration::ZERO);
            let result = client(&url).generate("Chào", "vi-maianh");
            assert!(matches!(result, Err(Error::Upstream(_))), "{result:?}");
            server.join().unwrap();
        }
    }

    #[test]
    fn a_silent_server_ends_in_a_timeout() {
        let (url, server) = serve(b"", Duration::from_secs(2));
        let started = std::time::Instant::now();
        let result = client(&url).generate("Chào", "vi-maianh");
        assert_eq!(result, Err(Error::Upstream("VieNeu did not answer")));
        assert!(started.elapsed() < Duration::from_millis(1500));
        server.join().unwrap();
    }

    #[test]
    fn unusual_addresses_are_refused() {
        let key = Secret::new("k");
        for url in
            ["file:///etc/passwd", "http://user:pw@host", "http://host/?q=1", "http://host/#x", "host", ""]
        {
            assert!(VieNeu::new(url, &key).is_err(), "{url}");
        }
        assert!(VieNeu::new("https://voice.internal:8443/tts/", &key).is_ok());
        assert_eq!(client("http://h").generate("a", "vi-vais"), Err(Error::Failed("Voice disabled")));
    }
}
