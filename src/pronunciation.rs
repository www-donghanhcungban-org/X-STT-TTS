//! Administrator-supplied DongLao pronunciations. No user-provided markup.
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

use crate::error::{Error, Result};

const INVALID: Error = Error::Failed("Invalid SPEECH_PRONUNCIATIONS");
const LIMIT: u64 = 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    voice: String,
    term: String,
    say: Option<String>,
    phonemes: Option<String>,
}

enum Reading {
    Spelling(String),
    Isolated(String),
}

#[derive(Default)]
pub(crate) struct Dictionary(HashMap<String, HashMap<String, Reading>>);

pub(crate) enum Input<'a> {
    Text(Cow<'a, str>),
    Phonemes(&'a str),
}

impl Dictionary {
    pub fn open(path: &Path, valid: impl Fn(&str) -> bool, supported: impl Fn(&str) -> bool) -> Result<Self> {
        let mut data = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut data))
            .map_err(|_| INVALID)?;
        if data.len() as u64 > LIMIT {
            return Err(INVALID);
        }
        let entries: Vec<Entry> = serde_json::from_slice(&data).map_err(|_| INVALID)?;
        if entries.is_empty() {
            return Err(INVALID);
        }
        let mut dict = Self::default();
        for entry in entries {
            let word: String = entry.term.nfc().collect();
            if !valid(&entry.voice)
                || !(1..=64).contains(&word.chars().count())
                || !word.chars().all(char::is_alphanumeric)
            {
                return Err(INVALID);
            }
            let clean = |s: &str| {
                !s.is_empty() && s.trim() == s && s.chars().count() <= 96 && !s.chars().any(char::is_control)
            };
            let reading = match (entry.say, entry.phonemes) {
                (Some(s), None) if clean(&s) && s.chars().all(|c| c.is_alphanumeric() || c == ' ') => {
                    Reading::Spelling(s.nfc().collect())
                }
                (None, Some(s)) if clean(&s) && s.chars().any(char::is_alphabetic) && supported(&s) => {
                    Reading::Isolated(s)
                }
                _ => return Err(INVALID),
            };
            if dict.0.entry(entry.voice).or_default().insert(word, reading).is_some() {
                return Err(INVALID);
            }
        }
        Ok(dict)
    }

    pub fn apply<'a>(&'a self, voice: &str, text: &'a str) -> Result<Input<'a>> {
        let Some(entries) = self.0.get(voice) else { return Ok(Input::Text(Cow::Borrowed(text))) };
        if let Some(Reading::Isolated(phones)) = entries.get(text.trim()) {
            return Ok(Input::Phonemes(phones));
        }
        // Keep separators. Do not expand a replacement a second time.
        let mut output = String::new();
        let mut count = 0;
        let boundary = |c: char| c.is_whitespace() || ",;:!?…()[]“”\"".contains(c);
        for part in text.split_inclusive(boundary) {
            let core = part.trim_end_matches(boundary);
            let word = core.strip_suffix('.').unwrap_or(core);
            let spelling = match entries.get(word) {
                Some(Reading::Spelling(s)) => s.as_str(),
                _ => word,
            };
            let suffix = &part[word.len()..];
            count += spelling.chars().count() + suffix.chars().count();
            if count > 4000 {
                return Err(Error::TooLong);
            }
            output.push_str(spelling);
            output.push_str(suffix);
        }
        Ok(Input::Text(Cow::Owned(output)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(bytes: &[u8]) -> Result<Dictionary> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rules.json");
        std::fs::write(&path, bytes).unwrap();
        Dictionary::open(&path, |v| v == "en", |p| p == "red")
    }

    #[test]
    fn match_whole_words_once_in_one_voice() {
        let dict = parse(
            br#"[
            {"voice":"en","term":"API","say":"A P I"},
            {"voice":"en","term":"A","say":"alpha"},
            {"voice":"en","term":"read","phonemes":"red"}
        ]"#,
        )
        .unwrap();
        let apply = |voice, text| {
            let Input::Text(s) = dict.apply(voice, text).unwrap() else { panic!() };
            s.into_owned()
        };
        assert_eq!(
            apply("en", "(API), api API2 x-API API.com read API."),
            "(A P I), api API2 x-API API.com read A P I."
        );
        assert_eq!(apply("vi", "API"), "API");
        assert!(matches!(dict.apply("en", "read"), Ok(Input::Phonemes("red"))));
        assert!(matches!(dict.apply("en", &"API ".repeat(900)), Err(Error::TooLong)));
    }

    #[test]
    fn reject_ambiguous_or_unsupported_rules() {
        for data in [
            "[]",
            "bad",
            r#"[{"voice":"en","term":"A","say":"a"},{"voice":"en","term":"A","say":"b"}]"#,
            r#"[{"voice":"xx","term":"A","say":"a"}]"#,
            r#"[{"voice":"en","term":"x x","say":"a"}]"#,
            r#"[{"voice":"en","term":"A","phonemes":"unsupported"}]"#,
            r#"[{"voice":"en","term":"A","say":"a","phonemes":"red"}]"#,
            r#"[{"voice":"en","term":"A","say":"<en>"}]"#,
        ] {
            assert!(matches!(parse(data.as_bytes()), Err(INVALID)))
        }
        assert!(matches!(parse(&vec![0; LIMIT as usize + 1]), Err(INVALID)));
    }
}
