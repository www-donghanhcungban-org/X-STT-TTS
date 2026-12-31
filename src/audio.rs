//! Bounded local audio conversion. Only pipe inputs, never a URL or filename.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde::Deserialize;

use crate::error::{Error, Result};

pub const RATE: usize = 16_000;
pub const MAX_SECONDS: usize = 300;
pub const MAX_SPEECH_SECONDS: usize = 600;
const TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Mp3,
    Wav,
    Pcm,
}

impl Format {
    pub fn mime(self) -> &'static str {
        match self {
            Self::Mp3 => "audio/mpeg",
            Self::Wav => "audio/wav",
            Self::Pcm => "application/octet-stream",
        }
    }
}

/// Run FFmpeg on a pipe. The process never outlives this call.
pub fn convert(data: &[u8], args: &[&str]) -> Result<Vec<u8>> {
    run("ffmpeg", data, args, TIMEOUT)
}

fn run(program: &str, data: &[u8], args: &[&str], timeout: Duration) -> Result<Vec<u8>> {
    let mut child = Command::new(program)
        .args(["-nostdin", "-hide_banner", "-loglevel", "error"])
        .args(["-protocol_whitelist", "pipe", "-threads", "1"])
        .args(args)
        .arg("pipe:1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Error::Failed("FFmpeg did not start"))?;
    let mut input = child.stdin.take().expect("stdin is piped");
    let mut output = child.stdout.take().expect("stdout is piped");
    thread::scope(|scope| {
        // FFmpeg may stop reading early. Its exit status tells whether that was an error.
        scope.spawn(move || input.write_all(data));
        let (send, receive) = mpsc::channel();
        scope.spawn(move || {
            let mut result = Vec::new();
            let read = output.read_to_end(&mut result).map(|_| result);
            #[allow(clippy::let_underscore_must_use, reason = "nobody waits after the time limit")]
            let _ = send.send(read);
        });
        let result = receive.recv_timeout(timeout);
        if result.is_err() {
            // Ends both threads: their pipes close with the process.
            #[allow(clippy::let_underscore_must_use, reason = "it fails only when FFmpeg has ended")]
            let _ = child.kill();
        }
        let status = child.wait().or(Err(Error::Failed("FFmpeg failed")))?;
        match result {
            Ok(Ok(bytes)) if status.success() => Ok(bytes),
            Ok(_) => Err(Error::Failed("FFmpeg failed")),
            Err(_) => Err(Error::Failed("FFmpeg timed out")),
        }
    })
}

/// Any supported recording to mono samples at 16 kHz.
pub fn decode(data: &[u8]) -> Result<Vec<f32>> {
    let limit = (MAX_SECONDS + 1).to_string();
    let rate = RATE.to_string();
    let formats = "wav,mp3,ogg,flac,matroska,webm,mov,mp4,m4a,3gp,3g2,mj2,aac";
    #[rustfmt::skip]
    let args = [
        "-xerror", "-format_whitelist", formats, "-i", "pipe:0", "-map", "0:a:0",
        "-t", &limit, "-ar", &rate, "-ac", "1", "-f", "s16le",
    ];
    let raw = convert(data, &args).map_err(|_| Error::InvalidAudio)?;
    if raw.is_empty() {
        return Err(Error::InvalidAudio);
    }
    if raw.len() > RATE * 2 * MAX_SECONDS {
        return Err(Error::TooLong);
    }
    let (pairs, _) = raw.as_chunks::<2>();
    Ok(pairs.iter().map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32768.0).collect())
}

/// Mono samples in [-1, 1] to 16-bit PCM.
pub fn pcm(samples: &[f32]) -> Vec<u8> {
    let quantize = |sample: &f32| (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
    samples.iter().flat_map(|sample| quantize(sample).to_le_bytes()).collect()
}

fn wav(pcm: &[u8], rate: usize) -> Vec<u8> {
    let size = pcm.len() as u32;
    let rate = rate as u32;
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    // 16 bytes of format: PCM, one channel.
    out.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend(b"\x02\0\x10\0data");
    out.extend(size.to_le_bytes());
    out.extend(pcm);
    out
}

/// Standard WAV sizes, raw 24 kHz PCM, or MP3 for the media worker.
pub fn encode(pcm: Vec<u8>, rate: usize, format: Format, speed: f64) -> Result<Vec<u8>> {
    if pcm.is_empty() || !pcm.len().is_multiple_of(2) {
        return Err(Error::Failed("Bad synthesized PCM"));
    }
    if pcm.len() > 2 * rate * MAX_SPEECH_SECONDS {
        return Err(Error::TooLong);
    }
    let rate_text = rate.to_string();
    let tempo = format!("atempo={speed}");
    let mut args = vec!["-f", "s16le", "-ar", &rate_text, "-ac", "1", "-i", "pipe:0"];
    let stretched = speed != 1.0;
    if stretched {
        args.extend(["-af", &tempo]);
    }
    match format {
        Format::Mp3 => {
            args.extend(["-c:a", "libmp3lame", "-b:a", "128k", "-f", "mp3"]);
            convert(&pcm, &args)
        }
        Format::Pcm => {
            args.extend(["-ar", "24000", "-f", "s16le"]);
            convert(&pcm, &args)
        }
        Format::Wav if stretched => {
            args.extend(["-f", "s16le"]);
            Ok(wav(&convert(&pcm, &args)?, rate))
        }
        Format::Wav => Ok(wav(&pcm, rate)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: usize, seconds: f64) -> Vec<u8> {
        let count = (rate as f64 * seconds) as usize;
        let wave = |i| (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.3;
        pcm(&(0..count).map(wave).collect::<Vec<_>>())
    }

    #[test]
    fn every_output_format_can_be_read_back() {
        for (format, speed, seconds) in [
            (Format::Mp3, 1.0, 2.0),
            (Format::Mp3, 2.0, 1.0),
            (Format::Wav, 1.0, 2.0),
            (Format::Wav, 0.5, 4.0),
        ] {
            let data = encode(tone(24000, 2.0), 24000, format, speed).unwrap();
            let samples = decode(&data).unwrap();
            let length = samples.len() as f64 / RATE as f64;
            assert!((length - seconds).abs() < 0.12, "{format:?} {speed}: {length}");
            assert!(samples.iter().any(|s| s.abs() > 0.2));
        }
        let raw = encode(tone(48000, 1.0), 48000, Format::Pcm, 1.0).unwrap();
        assert!(raw.len().abs_diff(48000) < 200, "{}", raw.len());
    }

    #[test]
    fn wav_header_has_real_sizes() {
        let data = encode(tone(16000, 0.5), 16000, Format::Wav, 1.0).unwrap();
        let field = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!((field(4) + 8, field(40) + 44), (data.len(), data.len()));
        assert_eq!((field(24), field(28)), (16000, 32000));
    }

    #[test]
    fn decode_rejects_text_playlists_and_empty_files() {
        let playlist = b"#EXTM3U\n#EXTINF:1,\nhttp://127.0.0.1/secret.mp3\n";
        let concat = b"ffconcat version 1.0\nfile /etc/passwd\n";
        for data in [&b""[..], b"not audio", playlist, concat] {
            assert_eq!(decode(data), Err(Error::InvalidAudio));
        }
        let mut cut = encode(tone(16000, 1.0), 16000, Format::Wav, 1.0).unwrap();
        cut.truncate(20);
        assert_eq!(decode(&cut), Err(Error::InvalidAudio));
        assert_eq!(decode(&wav(&[], 16000)), Err(Error::InvalidAudio));
    }

    #[test]
    fn long_audio_is_refused() {
        let quiet = wav(&vec![0; 2 * 8000 * 299], 8000);
        assert_eq!(decode(&quiet).unwrap().len(), RATE * 299);
        let long = wav(&vec![0; 2 * 8000 * (MAX_SECONDS + 1)], 8000);
        assert_eq!(decode(&long), Err(Error::TooLong));
        let speech = vec![0; 2 * 8000 * MAX_SPEECH_SECONDS + 2];
        assert_eq!(encode(speech, 8000, Format::Wav, 1.0), Err(Error::TooLong));
        for bad in [vec![], vec![0; 3]] {
            assert!(matches!(encode(bad, 8000, Format::Wav, 1.0), Err(Error::Failed(_))));
        }
    }

    #[test]
    fn a_stuck_or_missing_converter_ends_in_time() {
        // Ignores its input and writes silence for ever.
        let endless = ["-f", "lavfi", "-i", "anullsrc", "-f", "s16le"];
        let started = std::time::Instant::now();
        let result = run("ffmpeg", &[0; 1 << 20], &endless, Duration::from_millis(200));
        assert_eq!(result, Err(Error::Failed("FFmpeg timed out")));
        assert!(started.elapsed() < Duration::from_secs(5));
        let missing = run("no-such-converter", b"", &[], TIMEOUT);
        assert_eq!(missing, Err(Error::Failed("FFmpeg did not start")));
    }
}
