//! Whisper from a local CTranslate2 directory, on the CPU or an NVIDIA GPU.
//!
//! The features and the retry rules follow faster-whisper 1.2 (MIT). The voice detector already splits
//! the recording into regions shorter than one Whisper window, so there is no seeking and no timestamps.

use std::f64::consts::{LN_10, PI};
use std::io::Write;
use std::path::Path;

use ct2rs_sys as sys;
use flate2::Compression;
use flate2::write::ZlibEncoder;
use realfft::RealFftPlanner;

use crate::audio::RATE;
use crate::engine::{Language, Recognizer};
use crate::error::{Error, Result};

const FFT: usize = 400;
const HOP: usize = 160;
const FRAMES: usize = 3000;
const BINS: usize = FFT / 2 + 1;
/// Later attempts sample with more variety when a result repeats itself or is improbable.
const TEMPERATURES: [f32; 6] = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0];
const MAX_COMPRESSION: f64 = 2.4;
const MIN_LOG_PROBABILITY: f32 = -1.0;
const MAX_NO_SPEECH: f32 = 0.6;

pub struct Ct2 {
    model: sys::Whisper,
    filters: Vec<[f32; BINS]>,
}

struct Attempt {
    text: String,
    /// Average natural logarithm for each token.
    probability: f32,
    no_speech: f32,
}

impl Ct2 {
    /// Accepts a complete local directory only. Nothing is downloaded.
    pub fn open(folder: &Path, cuda: bool, threads: usize) -> Result<Self> {
        if !["model.bin", "config.json"].iter().all(|name| folder.join(name).is_file()) {
            return Err(Error::Failed("SPEECH_CT2_DIR needs model.bin, config.json and the vocabulary"));
        }
        let config = sys::Config {
            device: if cuda { sys::Device::CUDA } else { sys::Device::CPU },
            compute_type: if cuda { sys::ComputeType::FLOAT16 } else { sys::ComputeType::INT8 },
            num_threads_per_replica: threads,
            ..Default::default()
        };
        let model = sys::Whisper::new(folder, config)
            .map_err(|_| Error::Failed("CTranslate2 cannot load SPEECH_CT2_DIR on this device"))?;
        let filters = mel_filters(model.n_mels());
        let multilingual = model.is_multilingual().then_some(Self { model, filters });
        multilingual.ok_or(Error::Failed("SPEECH_CT2_DIR must hold a multilingual Whisper model"))
    }
}

impl Recognizer for Ct2 {
    fn hear(&mut self, region: &[f32], language: Language) -> Result<(String, String)> {
        let mut features = log_mel(region, &self.filters);
        let shape = [1, self.filters.len(), FRAMES];
        let view = sys::StorageView::new(&shape, &mut features, sys::Device::CPU)
            .or(Err(Error::Failed("CTranslate2 failed")))?;
        let encoded = self.model.encode(&view, false).or(Err(Error::Failed("CTranslate2 failed")))?;
        let token = match language {
            Language::Auto => {
                let found =
                    self.model.detect_language(&encoded).or(Err(Error::Failed("CTranslate2 failed")))?;
                let best = found.into_iter().flatten().next();
                best.ok_or(Error::Failed("CTranslate2 found no language"))?.language
            }
            known => format!("<|{}|>", known.code()),
        };
        let prompt = [vec!["<|startoftranscript|>", &token, "<|transcribe|>", "<|notimestamps|>"]];
        let mut attempt = |temperature: f32| {
            let sampled = temperature > 0.0;
            let options = sys::WhisperOptions {
                beam_size: if sampled { 1 } else { 5 },
                num_hypotheses: if sampled { 5 } else { 1 },
                sampling_topk: usize::from(!sampled),
                sampling_temperature: if sampled { temperature } else { 1.0 },
                return_scores: true,
                return_no_speech_prob: true,
                ..Default::default()
            };
            let result = self
                .model
                .generate(&encoded, &prompt, &options)
                .or(Err(Error::Failed("CTranslate2 failed")))?;
            let result = result.into_iter().next().ok_or(Error::Failed("CTranslate2 failed"))?;
            let best = result.sequences.first().zip(result.scores.first());
            let (tokens, score) = best.ok_or(Error::Failed("CTranslate2 failed"))?;
            let length = tokens.len() as f32;
            let probability = score * length / (length + 1.0);
            Ok(Attempt { text: decode(tokens), probability, no_speech: result.no_speech_prob })
        };
        let text = decide(&mut attempt)?;
        // Silence says nothing about the language.
        let code = if text.is_empty() { "" } else { token.trim_matches(['<', '|', '>']) };
        let code = code.to_owned();
        Ok((text, code))
    }
}

/// Try with more and more variety until a result is probable and does not repeat itself. When none
/// passes, take the most probable one, if possible among those that do not repeat themselves.
fn decide(attempt: &mut dyn FnMut(f32) -> Result<Attempt>) -> Result<String> {
    let mut best: Option<(bool, Attempt)> = None;
    for temperature in TEMPERATURES {
        let made = attempt(temperature)?;
        let improbable = made.probability < MIN_LOG_PROBABILITY;
        if improbable && made.no_speech > MAX_NO_SPEECH {
            return Ok(String::new());
        }
        let varied = compression(&made.text) <= MAX_COMPRESSION;
        if varied && !improbable {
            return Ok(made.text);
        }
        let better = |(kept, old): &(bool, Attempt)| (varied, made.probability) > (*kept, old.probability);
        if best.as_ref().is_none_or(better) {
            best = Some((varied, made));
        }
    }
    Ok(best.map(|(_, attempt)| attempt.text).unwrap_or_default())
}

fn compression(text: &str) -> f64 {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    let packed = encoder.write_all(text.as_bytes()).and_then(|()| encoder.finish());
    packed.map_or(0.0, |packed| text.len() as f64 / packed.len() as f64)
}

/// Whisper tokens spell each byte with one printable character, as GPT-2 does.
fn decode(tokens: &[String]) -> String {
    let letters = tokens.iter().filter(|token| !token.starts_with("<|")).flat_map(|token| token.chars());
    let bytes: Vec<u8> = letters.filter_map(byte).collect();
    String::from_utf8_lossy(&bytes).trim().to_owned()
}

fn byte(letter: char) -> Option<u8> {
    let printable = |b: u32| matches!(b, 0x21..=0x7e | 0xa1..=0xac | 0xae..=0xff);
    let code = u32::from(letter);
    let value = if code < 256 {
        printable(code).then_some(code)
    } else {
        (0..256).filter(|b| !printable(*b)).nth(code as usize - 256)
    };
    value.and_then(|value| u8::try_from(value).ok())
}

/// Slaney filters: linear below 1 kHz, logarithmic above, with equal energy in every band.
fn mel_filters(bands: usize) -> Vec<[f32; BINS]> {
    const TOP: f64 = 45.245_640_471_924_965;
    let hertz: Vec<f64> =
        (0..bands + 2)
            .map(|i| TOP * i as f64 / (bands + 1) as f64)
            .map(|mel| {
                if mel < 15.0 {
                    mel * 200.0 / 3.0
                } else {
                    1000.0 * ((mel - 15.0) * 6.4f64.ln() / 27.0).exp()
                }
            })
            .collect();
    let band = |edges: &[f64]| {
        std::array::from_fn(|bin| {
            let at = bin as f64 * RATE as f64 / FFT as f64;
            let rise = (at - edges[0]) / (edges[1] - edges[0]);
            let fall = (edges[2] - at) / (edges[2] - edges[1]);
            (rise.min(fall).max(0.0) * 2.0 / (edges[2] - edges[0])) as f32
        })
    };
    hertz.windows(3).map(band).collect()
}

/// Bands by frames, one row after another. Frames after the recording stay zero.
fn log_mel(samples: &[f32], filters: &[[f32; BINS]]) -> Vec<f32> {
    let half = FFT / 2;
    let mut padded = samples[..samples.len().min(FRAMES * HOP)].to_vec();
    padded.resize((padded.len() + HOP).max(FFT), 0.0);
    let frames = (padded.len() / HOP).min(FRAMES);
    let end = padded.len();
    let mirrored: Vec<f32> = (1..=half)
        .rev()
        .map(|i| padded[i])
        .chain(padded.iter().copied())
        .chain((2..half + 2).map(|i| padded[end - i]))
        .collect();
    let window: Vec<f32> =
        (0..FFT).map(|i| (0.5 - 0.5 * (2.0 * PI * i as f64 / FFT as f64).cos()) as f32).collect();
    let transform = RealFftPlanner::<f32>::new().plan_fft_forward(FFT);
    let (mut input, mut spectrum) = (transform.make_input_vec(), transform.make_output_vec());
    let mut found = vec![0.0; filters.len() * FRAMES];
    let mut loudest = f32::MIN;
    for frame in 0..frames {
        for ((slot, sample), weight) in input.iter_mut().zip(&mirrored[frame * HOP..]).zip(&window) {
            *slot = sample * weight;
        }
        transform.process(&mut input, &mut spectrum).expect("both buffers come from this transform");
        for (band, filter) in filters.iter().enumerate() {
            let energy: f32 = filter.iter().zip(&spectrum).map(|(weight, bin)| weight * bin.norm_sqr()).sum();
            let level = energy.max(1e-10).ln() / LN_10 as f32;
            loudest = loudest.max(level);
            found[band * FRAMES + frame] = level;
        }
    }
    for row in found.chunks_mut(FRAMES) {
        for level in &mut row[..frames] {
            *level = (level.max(loudest - 8.0) + 4.0) / 4.0;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_become_vietnamese_text() {
        let tokens = ["<|vi|>", "ĠXin", "Ġch", "Ãł", "o", "<|endoftext|>"].map(str::to_owned);
        assert_eq!(decode(&tokens), "Xin chào");
        assert_eq!(decode(&[]), "");
        // Every byte has exactly one spelling.
        let mut bytes: Vec<u8> = (0..0x144).filter_map(char::from_u32).filter_map(byte).collect();
        bytes.sort_unstable();
        assert_eq!(bytes, (0..=255).collect::<Vec<u8>>());
    }

    #[test]
    fn doubtful_results_are_tried_again() {
        let loops = "tiếng ".repeat(60);
        let run = |answers: &[(&str, f32, f32)]| {
            let mut temperatures = Vec::new();
            let text = decide(&mut |temperature| {
                let (text, probability, no_speech) = answers[temperatures.len().min(answers.len() - 1)];
                temperatures.push(temperature);
                Ok(Attempt { text: text.to_owned(), probability, no_speech })
            });
            (text.unwrap(), temperatures.len())
        };
        assert_eq!(run(&[("đúng", -0.5, 0.0)]), ("đúng".into(), 1));
        assert_eq!(
            run(&[(&loops, -0.1, 0.0), ("nhiễu", -3.0, 0.1), ("đúng", -0.5, 0.9)]),
            ("đúng".into(), 3)
        );
        assert_eq!(run(&[("bịa", -1.5, 0.9)]), (String::new(), 1), "silence");
        // Nothing passes: probable, but a loop, loses against improbable text.
        assert_eq!(run(&[(&loops, -0.1, 0.0), ("a", -3.0, 0.0), ("b", -2.0, 0.0), ("c", -4.0, 0.0)]).0, "b");
        assert_eq!(run(&[(&loops, -0.1, 0.0)]), (loops.clone(), 6));
        assert_eq!(decide(&mut |_| Err(Error::Busy)), Err(Error::Busy));
        assert!(compression("Xin chào các bạn") < MAX_COMPRESSION);
    }

    /// The numbers come from the feature extractor of faster-whisper 1.2.1 for the same signal.
    #[test]
    fn features_match_faster_whisper() {
        let noise = |i: usize| ((i * 7919 % 2003) as f64 / 2003.0 - 0.5) * 0.3 * i as f64 / 8000.0;
        let signal: Vec<f32> = (0..8000).map(|i| noise(i) as f32).collect();
        let cases = [
            (
                80,
                [
                    (0, 0, -0.91804),
                    (5, 10, -0.28245),
                    (20, 20, 0.78145),
                    (79, 49, 0.38366),
                    (12, 50, 0.47647),
                ],
            ),
            (
                128,
                [
                    (0, 0, -0.93016),
                    (5, 10, -0.35999),
                    (20, 20, -0.01118),
                    (127, 49, 0.45059),
                    (12, 50, 0.08068),
                ],
            ),
        ];
        for (bands, points) in cases {
            let found = log_mel(&signal, &mel_filters(bands));
            assert_eq!(found.len(), bands * FRAMES);
            for (band, frame, want) in points {
                let got = found[band * FRAMES + frame];
                assert!(
                    (got - want).abs() < 1e-3,
                    "{bands} bands, ({band}, {frame}): {got} instead of {want}"
                );
            }
            assert_eq!(found[51], 0.0, "nothing after the recording");
        }
    }

    #[test]
    fn any_length_is_framed() {
        let filters = mel_filters(80);
        for length in [1, 400, FRAMES * HOP * 2] {
            assert_eq!(log_mel(&vec![0.1; length], &filters).len(), 80 * FRAMES);
        }
    }
}
