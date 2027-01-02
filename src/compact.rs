//! Small Vietnamese and English pair, both written in Rust: TinyASR and DongLao-TTS.

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::Path;

use flate2::read::GzDecoder;
use serde::Deserialize;

use crate::audio;
use crate::engine::{Language, Listener, Narrator, Segment, TimedWord};
use crate::error::{Error, Result};
use crate::models;
use crate::pronunciation::{Dictionary, Input};

const VOICE_PREFIX: &str = "dl-";
const PAUSE: f64 = 0.7;
const MAX_CUE_SECONDS: f64 = 7.0;
const MAX_CUE_CHARS: usize = 84;
/// Longest text that DongLao speaks in one piece.
const MAX_PIECE_CHARS: usize = 180;
const LATENT: usize = 64;

/// Group timed words into subtitle cues at sentence ends, pauses and reading limits.
pub fn cues(words: &[TimedWord], duration: f64) -> Vec<Segment> {
    let mut cues: Vec<Segment> = Vec::new();
    let mut open: Option<(f64, String)> = None;
    for (i, word) in words.iter().enumerate() {
        let (start, text) = match open.take() {
            None => (word.start, word.word.clone()),
            Some((start, line)) => (start, format!("{line} {}", word.word)),
        };
        let after = words.get(i + 1);
        let ends = after.is_none_or(|after| {
            word.word.ends_with(['.', '!', '?', '…'])
                || after.start - word.end > PAUSE
                || after.end - start > MAX_CUE_SECONDS
                || text.chars().count() + 1 + after.word.chars().count() > MAX_CUE_CHARS
        });
        if ends {
            // Word ends mark the last token, slightly before the sound stops.
            let limit = after.map_or(duration, |after| after.start);
            let end = start.max((word.end + 0.3).min(limit));
            cues.push(Segment { id: cues.len(), start, end, text });
        } else {
            open = Some((start, text));
        }
    }
    cues
}

/// Raise quiet recordings. The voice detector drops part of a sentence far below -20 dBFS.
pub fn louder(mut samples: Vec<f32>) -> Vec<f32> {
    let peak = samples.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
    if peak > 0.0 && peak < 0.1 {
        let gain = (0.5 / peak).min(100.0);
        samples.iter_mut().for_each(|sample| *sample *= gain);
    }
    samples
}

fn unpack(root: &Path, name: &str) -> Result<Vec<u8>> {
    let damaged = |_| Error::Failed("A TinyASR file is missing or damaged. Run xspeech models");
    let packed = std::fs::read(root.join(name)).map_err(damaged)?;
    let mut data = Vec::new();
    GzDecoder::new(&packed[..]).read_to_end(&mut data).map_err(damaged)?;
    Ok(data)
}

pub struct TinyAsr {
    vi: tinyasr::Models,
    en: tinyasr::Models,
    lid: tinyasr::lid::Model,
}

impl TinyAsr {
    pub fn open(root: &Path, threads: usize) -> Result<Self> {
        let vad = unpack(root, models::TINY_VAD)?;
        let load = |name| {
            let asr = unpack(root, name)?;
            let mut model =
                tinyasr::Models::load(tinyasr::Files { asr: &asr, vad: &vad }).map_err(Error::Failed)?;
            model.set_threads(threads);
            Ok(model)
        };
        let mut lid =
            tinyasr::lid::Model::from_bytes(&unpack(root, models::TINY_LID)?).map_err(Error::Failed)?;
        lid.set_vad(&vad).map_err(Error::Failed)?;
        Ok(Self { vi: load(models::TINY_VI)?, en: load(models::TINY_EN)?, lid })
    }
}

impl Listener for TinyAsr {
    /// Vietnamese or English. Recordings without speech count as Vietnamese.
    fn detect(&self, samples: &[f32]) -> Language {
        match self.lid.detect(samples, &["vi", "en"]) {
            Some((name, _)) if name == "en" => Language::En,
            _ => Language::Vi,
        }
    }

    fn words(&self, samples: &[f32], language: Language) -> Result<Vec<TimedWord>> {
        let (model, code) = match language {
            Language::En => (&self.en, "en"),
            _ => (&self.vi, "vi"),
        };
        let job = tinyasr::Transcription::new(model, code, tinyasr::DEFAULT_BEAM);
        let mut job = job.or(Err(Error::Failed("TinyASR rejected the request")))?;
        if language == Language::En && samples.len() <= 32_000 {
            job.prefer_short_speech();
        }
        job.push(samples);
        job.finish();
        // Times are good to 40 ms. Two decimals keep the JSON readable.
        let round = |seconds: f32| (f64::from(seconds) * 100.0).round() / 100.0;
        Ok(job
            .flatten()
            .filter_map(|word| {
                let text = word.text.trim();
                (!text.is_empty()).then(|| TimedWord {
                    word: text.to_owned(),
                    start: round(word.start),
                    end: round(word.end),
                })
            })
            .collect())
    }
}

/// One entry of the voice catalog.
#[derive(Clone, Debug, Deserialize)]
pub struct Voice {
    pub id: String,
    pub name: String,
    pub gender: String,
    pub lang: String,
    #[serde(default)]
    pub region: String,
}

/// The voices of DongLao, in catalog order.
pub fn catalog(root: &Path) -> Result<Vec<Voice>> {
    #[derive(Deserialize)]
    struct Catalog {
        voices: Vec<Voice>,
    }
    std::fs::read(root.join(models::DONGLAO_CATALOG))
        .ok()
        .and_then(|data| serde_json::from_slice::<Catalog>(&data).ok())
        .map(|catalog| catalog.voices)
        .ok_or(Error::Failed("The voice list is missing or damaged. Run xspeech models"))
}

/// Rows of 64 values from a NumPy array of little-endian float32.
fn parse_npy(data: &[u8]) -> Option<Vec<f32>> {
    // Format 1.0: magic, version, 16-bit header length.
    let (prefix, rest) = data.split_at_checked(10)?;
    if &prefix[..8] != b"\x93NUMPY\x01\0" {
        return None;
    }
    let length = u16::from_le_bytes([prefix[8], prefix[9]]) as usize;
    let (header, body) = rest.split_at_checked(length)?;
    let header: String = std::str::from_utf8(header).ok()?.split_whitespace().collect();
    let shape = header.split_once("'shape':(")?.1.split_once(')')?.0;
    let rows: usize = shape.strip_suffix(",64")?.parse().ok()?;
    let (values, tail) = body.as_chunks::<4>();
    if !header.contains("'descr':'<f4'") || !tail.is_empty() || values.len() != rows.checked_mul(LATENT)? {
        return None;
    }
    let value = |at: usize| f32::from_le_bytes(values[at]);
    // NumPy stores some of the voices column by column.
    let by_column = header.contains("'fortran_order':True");
    let place = |i: usize| if by_column { i % LATENT * rows + i / LATENT } else { i };
    Some((0..values.len()).map(|i| value(place(i))).collect())
}

type Presets = (Vec<String>, HashMap<String, donglaotts::Voice>);

/// Every voice of the catalog, from a NumPy archive with one array per voice.
fn presets(packed: Vec<u8>, catalog: &[Voice]) -> Option<Presets> {
    let mut archive = zip::ZipArchive::new(Cursor::new(packed)).ok()?;
    let (mut names, mut voices) = (Vec::new(), HashMap::new());
    for entry in catalog {
        let mut data = Vec::new();
        archive.by_name(&format!("{}.npy", entry.id)).ok()?.read_to_end(&mut data).ok()?;
        let name = format!("{VOICE_PREFIX}{}", entry.id);
        voices.insert(name.clone(), donglaotts::Voice::new(parse_npy(&data)?).ok()?);
        names.push(name);
    }
    Some((names, voices))
}

/// The samples of each piece, and whether every piece reached its end marker.
type Spoken = (Vec<Vec<f32>>, bool);

/// Join the pieces with the pause after each one. A sentence that never reached its end marker
/// may be cut, so try once more with another seed before failing.
fn join(pauses: &[usize], speak: &mut dyn FnMut(u64) -> Result<Spoken>) -> Result<Vec<f32>> {
    for seed in 0..2 {
        let (pieces, finished) = speak(seed)?;
        let mut samples = Vec::new();
        for (i, (piece, pause)) in pieces.iter().zip(pauses).enumerate() {
            samples.extend_from_slice(piece);
            if i + 1 < pieces.len() {
                samples.resize(samples.len() + pause, 0.0);
            }
        }
        if finished && !samples.is_empty() && samples.iter().all(|s| s.is_finite()) {
            return Ok(samples);
        }
    }
    Err(Error::Failed("Incomplete synthesis"))
}

/// Preset voices only. Their authors describe them as synthetic, not recordings of people.
pub struct DongLao {
    dictionary: Dictionary,
    engine: donglaotts::Engine,
    frontend: donglaotts::Frontend,
    voices: HashMap<String, donglaotts::Voice>,
    names: Vec<String>,
}

impl DongLao {
    pub fn open(root: &Path, threads: usize) -> Result<Self> {
        let file = |name: &str| {
            let path = root.join(name);
            let missing = Error::Failed("A DongLao file is missing. Run xspeech models");
            if path.is_file() { Ok(path) } else { Err(missing) }
        };
        let damaged = Error::Failed("A DongLao file is damaged");
        let engine = donglaotts::Engine::open(&file(models::DONGLAO)?, threads).map_err(|_| damaged)?;
        let frontend = donglaotts::Frontend::open(&file(models::DONGLAO_DICTIONARY)?).map_err(|_| damaged)?;
        let packed = std::fs::read(file(models::DONGLAO_VOICES)?).map_err(|_| damaged)?;
        let (names, voices) = presets(packed, &catalog(root)?).ok_or(damaged)?;
        Ok(Self { engine, frontend, voices, names, dictionary: Dictionary::default() })
    }

    pub fn load_pronunciations(&mut self, path: &Path) -> Result<()> {
        self.dictionary = Dictionary::open(
            path,
            |id| self.voices.contains_key(id),
            |s| self.engine.tokens(s).len() == s.chars().count(),
        )?;
        Ok(())
    }

    pub fn voices(&self) -> &[String] {
        &self.names
    }

    /// Phonemes of each piece and the silence after it, in samples.
    pub fn pieces(&self, text: &str) -> Vec<(String, usize)> {
        donglaotts::split_chunks(text, MAX_PIECE_CHARS)
            .into_iter()
            .map(|(piece, end)| {
                (self.frontend.phonemize(&piece), end.pause_ms() * donglaotts::SAMPLE_RATE / 1000)
            })
            .filter(|(phonemes, _)| !phonemes.is_empty())
            .collect()
    }
}

impl Narrator for DongLao {
    fn generate(&self, text: &str, voice: &str) -> Result<(Vec<u8>, usize)> {
        let input = self.dictionary.apply(voice, text)?;
        let voice = self.voices.get(voice).ok_or(Error::Failed("Voice disabled"))?;
        let (phonemes, pauses): (Vec<_>, Vec<_>) = match input {
            Input::Text(text) => self.pieces(&text).into_iter().unzip(),
            Input::Phonemes(s) => (vec![s.to_owned()], vec![0]),
        };
        let tokens: Vec<_> = phonemes.iter().map(|piece| self.engine.tokens(piece)).collect();
        if tokens.is_empty() {
            return Err(Error::Failed("Nothing to say"));
        }
        // Fixed seeds keep repeated requests cacheable.
        let mut speak = |seed| {
            let params = |i| donglaotts::Params { seed: seed + i, ..self.engine.defaults() };
            let requests: Vec<_> = (0..)
                .zip(&tokens)
                .map(|(i, tokens)| donglaotts::Request { tokens, voice, params: params(i) })
                .collect();
            let spoken = self.engine.synthesize_batch(&requests, 8);
            let spoken = spoken.or(Err(Error::Failed("DongLao rejected the text")))?;
            let finished = spoken.iter().all(|(_, stats)| stats.finished);
            Ok((spoken.into_iter().map(|(samples, _)| samples).collect(), finished))
        };
        let samples = join(&pauses, &mut speak)?;
        Ok((audio::pcm(&samples), donglaotts::SAMPLE_RATE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, start: f64, end: f64) -> TimedWord {
        TimedWord { word: text.into(), start, end }
    }

    #[test]
    fn cues_end_at_sentences_and_pauses() {
        let words = [
            word("Xin", 0.1, 0.3),
            word("chào.", 0.4, 0.6),
            word("Hôm", 0.7, 0.9),
            word("nay", 1.0, 1.2),
            word("vui", 2.5, 2.8),
        ];
        let found = cues(&words, 2.9);
        let texts: Vec<_> = found.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts, ["Xin chào.", "Hôm nay", "vui"]);
        // A cue never overlaps the next one or passes the end of the recording.
        assert_eq!((found[0].start, found[0].end), (0.1, 0.7));
        assert_eq!((found[1].end, found[2].end, found[2].id), (1.5, 2.9, 2));
        assert!(cues(&[], 1.0).is_empty());
        assert_eq!(cues(&[word("a", 3.0, 3.1)], 2.0)[0].end, 3.0);
    }

    #[test]
    fn cues_stay_readable() {
        let words: Vec<_> =
            (0..200).map(|i| word("tiếng", f64::from(i) * 0.1, f64::from(i) * 0.1 + 0.08)).collect();
        let found = cues(&words, 20.0);
        assert!(found.len() > 2);
        for cue in &found {
            assert!(cue.text.chars().count() <= MAX_CUE_CHARS && cue.end - cue.start <= MAX_CUE_SECONDS);
        }
        let joined: Vec<_> = found.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(joined.join(" "), vec!["tiếng"; 200].join(" "));
    }

    #[test]
    fn quiet_recordings_are_raised_with_a_limit() {
        let raised = louder(vec![0.01, -0.05]);
        assert!((raised[0] - 0.1).abs() < 1e-6 && (raised[1] + 0.5).abs() < 1e-6);
        assert_eq!(louder(vec![0.001]), [0.1]);
        assert_eq!(louder(vec![0.2, -0.1]), [0.2, -0.1]);
        assert_eq!(louder(vec![0.0; 3]), [0.0; 3]);
        assert!(louder(vec![]).is_empty());
    }

    fn npy(header: &str, values: impl Iterator<Item = f32>) -> Vec<u8> {
        let mut data = b"\x93NUMPY\x01\0".to_vec();
        data.extend((header.len() as u16).to_le_bytes());
        data.extend(header.as_bytes());
        data.extend(values.flat_map(f32::to_le_bytes));
        data
    }

    #[test]
    fn voices_are_read_in_row_order() {
        let rows = |order| format!("{{'descr': '<f4', 'fortran_order': {order}, 'shape': (2, 64), }}\n");
        let count = 0..128_u16;
        let plain = parse_npy(&npy(&rows("False"), count.clone().map(f32::from))).unwrap();
        assert_eq!((plain[1], plain[64]), (1.0, 64.0));
        let turned = parse_npy(&npy(&rows("True"), count.clone().map(f32::from))).unwrap();
        assert_eq!((turned[1], turned[64]), (2.0, 1.0));
        assert!(parse_npy(&npy(&rows("False"), count.clone().skip(1).map(f32::from))).is_none());
        let doubles = rows("False").replace("<f4", "<f8");
        assert!(parse_npy(&npy(&doubles, count.map(f32::from))).is_none());
        for junk in [&b""[..], b"\x93NUMPY\x01\0\xff\xff{}", b"PK\x03\x04 not an array"] {
            assert!(parse_npy(junk).is_none());
        }
    }

    #[test]
    fn malformed_voice_shapes_are_rejected() {
        for shape in ["", "'shape':(2,64", "'shape':(2,63)", "'shape':(x,64)"] {
            assert!(parse_npy(&npy(shape, std::iter::empty())).is_none());
        }
        let oversized = usize::MAX / LATENT + 1;
        let header = format!("{{'descr':'<f4','shape':({oversized},64)}}");
        assert!(parse_npy(&npy(&header, std::iter::empty())).is_none());
        let mut invalid = npy("x", std::iter::empty());
        invalid[10] = 0xff;
        assert!(parse_npy(&invalid).is_none());
    }

    #[test]
    fn missing_files_name_the_remedy() {
        let empty = tempfile::tempdir().unwrap();
        let failures = [
            TinyAsr::open(empty.path(), 1).err(),
            DongLao::open(empty.path(), 1).err(),
            catalog(empty.path()).err(),
        ];
        for error in failures {
            assert!(error.unwrap().to_string().contains("Run xspeech models"));
        }
    }

    #[test]
    fn presets_come_from_the_catalog() {
        use std::io::Write;
        let header = format!("{{'descr': '<f4', 'fortran_order': False, 'shape': (2, {LATENT}), }}");
        let array = npy(&header, (0..2 * LATENT).map(|i| i as f32));
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        archive.start_file("an.npy", zip::write::SimpleFileOptions::default()).unwrap();
        archive.write_all(&array).unwrap();
        archive.start_file("broken.npy", zip::write::SimpleFileOptions::default()).unwrap();
        archive.write_all(b"invalid").unwrap();
        archive.start_file("nan.npy", zip::write::SimpleFileOptions::default()).unwrap();
        archive.write_all(&npy(&header, std::iter::repeat_n(f32::NAN, 2 * LATENT))).unwrap();
        let packed = archive.finish().unwrap().into_inner();
        let voice = |id: &str| Voice {
            id: id.into(),
            name: "An".into(),
            gender: "f".into(),
            lang: "vi".into(),
            region: String::new(),
        };
        let (names, voices) = presets(packed.clone(), &[voice("an")]).unwrap();
        assert!(names == ["dl-an"] && voices.contains_key("dl-an"));
        for id in ["missing", "broken", "nan"] {
            assert!(presets(packed.clone(), &[voice("an"), voice(id)]).is_none(), "{id}");
        }
        assert!(presets(b"damaged".to_vec(), &[]).is_none());
    }

    #[test]
    fn an_unfinished_sentence_is_tried_once_more() {
        let mut seeds = Vec::new();
        let made = join(&[2, 5], &mut |seed| {
            seeds.push(seed);
            Ok((vec![vec![0.5], vec![0.25]], seed == 1))
        });
        assert_eq!((made, seeds), (Ok(vec![0.5, 0.0, 0.0, 0.25]), vec![0, 1]));
        assert_eq!(
            join(&[0], &mut |_| Ok((vec![vec![0.5]], false))),
            Err(Error::Failed("Incomplete synthesis"))
        );
        assert!(join(&[0], &mut |_| Ok((vec![vec![f32::NAN]], true))).is_err());
        assert_eq!(join(&[0], &mut |_| Err(Error::Busy)), Err(Error::Busy));
    }
}
