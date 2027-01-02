//! Administrator-supplied DongLao pronunciations. No user-provided markup.
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

use crate::error::{Error, Result};

const INVALID: Error = Error::Failed("Invalid SPEECH_PRONUNCIATIONS entry");
const UNREADABLE: Error = Error::Failed("Cannot read SPEECH_PRONUNCIATIONS");
const OVERSIZE: Error = Error::Failed("SPEECH_PRONUNCIATIONS is over 1 MiB");
const NOT_A_LIST: Error = Error::Failed("SPEECH_PRONUNCIATIONS is not a JSON list of entries");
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
            .map_err(|_| UNREADABLE)?;
        if data.len() as u64 > LIMIT {
            return Err(OVERSIZE);
        }
        let entries: Vec<Entry> = serde_json::from_slice(&data).map_err(|_| NOT_A_LIST)?;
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
            // Compose before checking: combining marks alone are not alphanumeric.
            let say: Option<String> = entry.say.map(|s| s.nfc().collect());
            let reading = match (say, entry.phonemes) {
                (Some(s), None) if clean(&s) && s.chars().all(|c| c.is_alphanumeric() || c == ' ') => {
                    Reading::Spelling(s)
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
        let boundary = |c: char| c.is_whitespace() || ",;:!?…()[]“”«»—\"".contains(c);
        // A comma or colon between digits belongs to the number: 1,5kg or 10:30.
        let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        let mut previous = None;
        let mut chars = text.char_indices().peekable();
        let mut start = 0;
        let parts = std::iter::from_fn(|| {
            while let Some((at, c)) = chars.next() {
                let next = chars.peek().map(|&(_, c)| c);
                let number = matches!(c, ',' | ':') && digit(previous) && digit(next);
                previous = Some(c);
                if boundary(c) && !number {
                    let end = at + c.len_utf8();
                    return Some(&text[std::mem::replace(&mut start, end)..end]);
                }
            }
            (start < text.len()).then(|| &text[std::mem::replace(&mut start, text.len())..])
        });
        for part in parts {
            // Only the last character of a part can be a boundary.
            let core = part.strip_suffix(boundary).unwrap_or(part);
            let word = core.trim_end_matches('.');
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
    fn trailing_dots_and_quotes_end_a_word() {
        let dict = parse(br#"[{"voice":"en","term":"OTP","say":"code"}]"#).unwrap();
        let Input::Text(s) = dict.apply("en", "OTP... \u{ab}OTP\u{bb} OTP\u{2014}OTP").unwrap() else {
            panic!()
        };
        assert_eq!(s, "code... \u{ab}code\u{bb} code\u{2014}code");
    }

    #[test]
    fn numbers_stay_whole() {
        let dict =
            parse(br#"[{"voice":"en","term":"5kg","say":"five"},{"voice":"en","term":"30","say":"x"}]"#)
                .unwrap();
        let Input::Text(s) = dict.apply("en", "1,5kg 10:30 5kg, 30: 30").unwrap() else { panic!() };
        assert_eq!(s, "1,5kg 10:30 five, x: x");
    }

    #[test]
    fn decomposed_unicode_is_composed_first() {
        let dict = parse(
            "[{\"voice\":\"en\",\"term\":\"Ha\u{300}\",\"say\":\"Ha\u{300} N\u{f4}\u{323}i\"}]".as_bytes(),
        )
        .unwrap();
        let Input::Text(s) = dict.apply("en", "H\u{e0}").unwrap() else { panic!() };
        assert_eq!(s, "H\u{e0} N\u{1ed9}i");
    }

    #[test]
    fn reject_ambiguous_or_unsupported_rules() {
        for data in [
            "[]",
            r#"[{"voice":"en","term":"A","say":"a"},{"voice":"en","term":"A","say":"b"}]"#,
            r#"[{"voice":"xx","term":"A","say":"a"}]"#,
            r#"[{"voice":"en","term":"x x","say":"a"}]"#,
            r#"[{"voice":"en","term":"A","phonemes":"unsupported"}]"#,
            r#"[{"voice":"en","term":"A","say":"a","phonemes":"red"}]"#,
            r#"[{"voice":"en","term":"A","say":"<en>"}]"#,
        ] {
            assert!(matches!(parse(data.as_bytes()), Err(INVALID)))
        }
        assert!(matches!(parse(b"bad"), Err(NOT_A_LIST)));
        assert!(matches!(parse(&vec![0; LIMIT as usize + 1]), Err(OVERSIZE)));
        let missing = Dictionary::open(Path::new("/nonexistent"), |_| true, |_| true);
        assert!(matches!(missing, Err(UNREADABLE)));
    }
}
