//! Reproduce the short English offline experiment. Only local, trusted fixtures.
use flate2::read::GzDecoder;
use serde_json::json;
use std::io::{self, Read, Write};
use std::path::Path;
use xspeech::{audio, compact::louder, models};

fn load(root: &Path, name: &str) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    GzDecoder::new(std::fs::File::open(root.join(name))?).read_to_end(&mut data)?;
    Ok(data)
}

type Paths = Vec<(f32, String)>;

fn decode(
    model: &tinyasr::Models,
    samples: &[f32],
    beam: usize,
    padded: bool,
) -> Result<(String, Paths), String> {
    let mut job = tinyasr::Transcription::new(model, "en", beam)?;
    if beam == 12 {
        job.capture_short_paths();
    } else if samples.len() <= 32000 {
        job.prefer_short_speech();
    }
    if padded {
        job.push(&[0.; 8000]);
    }
    job.push(samples);
    if padded {
        job.push(&[0.; 8000]);
    }
    job.finish();
    let text = job.by_ref().flatten().map(|w| w.text).collect::<Vec<_>>().join(" ");
    Ok((text, job.take_short_paths()))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [root, dir, suffix, output] = args.as_slice() else {
        return Err("Expected MODELS AUDIO_DIR EXTENSION OUTPUT, one ID per line on stdin".into());
    };
    let ext = suffix.to_str().ok_or("Invalid extension")?;
    if !matches!(ext, "mp3" | "wav" | "pcm") {
        return Err("Expected mp3, wav or pcm".into());
    }
    let mut model = tinyasr::Models::load(tinyasr::Files {
        asr: &load(Path::new(root), models::TINY_EN)?,
        vad: &load(Path::new(root), models::TINY_VAD)?,
    })?;
    model.set_threads(1);
    let mut out = io::BufWriter::new(std::fs::File::create_new(output)?);
    for id in io::stdin().lines() {
        let id = id?;
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
            return Err("Invalid fixture ID".into());
        }
        let data = std::fs::read(Path::new(dir).join(format!("{id}.{ext}")))
            .map_err(|e| format!("Cannot read fixture {id}: {e}"))?;
        let samples = louder(if ext == "pcm" {
            let (pairs, rest) = data.as_chunks::<2>();
            if pairs.is_empty() || !rest.is_empty() {
                return Err(format!("Invalid PCM in fixture {id}").into());
            }
            pairs.iter().map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.).collect()
        } else {
            audio::decode(&data).map_err(|_| format!("Cannot decode fixture {id}"))?
        });
        let (wide, alternatives) =
            if samples.len() <= 32000 { decode(&model, &samples, 12, false)? } else { Default::default() };
        // D-027 counts the padding toward its two-second limit, so longer clips would lose it.
        let padded = if alternatives.is_empty() || samples.len() > 16000 {
            None
        } else {
            Some(decode(&model, &samples, tinyasr::DEFAULT_BEAM, true)?.0)
        };
        let baseline = decode(&model, &samples, tinyasr::DEFAULT_BEAM, false)?.0;
        writeln!(
            out,
            "{}",
            json!({"id":id,"baseline":baseline,"wide":wide,"alternatives":alternatives,"padded":padded})
        )?;
    }
    out.flush()?;
    Ok(())
}
