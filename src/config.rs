//! Every environment variable the service reads, validated once at startup.

use std::collections::HashMap;
use std::fmt;
use std::net::IpAddr;
use std::ops::RangeInclusive;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Compact,
    Bilingual,
    ViCpu,
}

impl Profile {
    pub fn name(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Bilingual => "bilingual",
            Self::ViCpu => "vi-cpu",
        }
    }
}

/// A value that never shows up in logs or debug output.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("***")
    }
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub api_key: Option<Secret>,
    pub host: String,
    pub port: u16,
    pub drain_seconds: u64,
    pub rate_per_minute: u32,
    pub queue: usize,
    pub queue_seconds: u64,
    pub profile: Profile,
    /// Whisper for English next to TinyASR. Only the compact profile uses it.
    pub whisper_for_english: bool,
    pub threads: usize,
    /// Calls that TinyASR and DongLao each run at the same time.
    pub parallel: usize,
    pub cuda: bool,
    pub models: PathBuf,
    pub pronunciations: Option<PathBuf>,
    pub bundles: Option<PathBuf>,
    pub ct2_dir: Option<PathBuf>,
    pub vieneu: Option<(String, Secret)>,
}

/// Names the variable. Never echoes its value.
#[derive(Debug, PartialEq, Eq)]
pub struct Invalid(pub String);

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Invalid configuration: {}", self.0)
    }
}

impl std::error::Error for Invalid {}

fn invalid<T>(message: impl Into<String>) -> Result<T, Invalid> {
    Err(Invalid(message.into()))
}

/// Whether the address is encrypted, or stays on this machine or a private network. A name without a
/// dot is one that Docker or the local network gives.
fn private_address(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    // Credentials before an @ can disguise the real host.
    if authority.contains('@') {
        return false;
    }
    let host = match authority.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    };
    match host.parse() {
        Ok(IpAddr::V4(address)) => address.is_loopback() || address.is_private(),
        Ok(IpAddr::V6(address)) => address.is_loopback() || address.is_unique_local(),
        Err(_) => !host.is_empty() && !host.contains(['.', ':']),
    }
}

struct Source(HashMap<String, String>);

impl Source {
    fn text(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    /// Compose passes an unset optional variable as an empty string.
    fn optional(&self, name: &str) -> Option<&str> {
        self.text(name).filter(|value| !value.is_empty())
    }

    fn number(&self, name: &str, default: u64, range: RangeInclusive<u64>) -> Result<u64, Invalid> {
        let Some(value) = self.text(name) else {
            return Ok(default);
        };
        match value.trim().parse() {
            Ok(number) if range.contains(&number) => Ok(number),
            _ => invalid(format!("{name} must be a whole number from {} to {}", range.start(), range.end())),
        }
    }

    fn choice<T: Copy>(&self, name: &str, default: T, choices: &[(&str, T)]) -> Result<T, Invalid> {
        let Some(value) = self.text(name) else {
            return Ok(default);
        };
        match choices.iter().find(|(text, _)| *text == value) {
            Some((_, choice)) => Ok(*choice),
            None => {
                let names: Vec<_> = choices.iter().map(|(text, _)| *text).collect();
                invalid(format!("{name} must be one of: {}", names.join(", ")))
            }
        }
    }
}

impl Settings {
    pub fn from_env() -> Result<Self, Invalid> {
        // A variable that is not Unicode counts as malformed text, which the checks then refuse.
        Self::load(
            std::env::vars_os().map(|(name, value)| {
                (name.to_string_lossy().into_owned(), value.to_string_lossy().into_owned())
            }),
        )
    }

    /// The key that callers must send. Only the server needs one.
    pub fn serving_key(&self) -> Result<&Secret, Invalid> {
        self.api_key.as_ref().ok_or_else(|| Invalid("SPEECH_API_KEY is required".into()))
    }

    pub fn load<K: Into<String>, V: Into<String>>(
        variables: impl IntoIterator<Item = (K, V)>,
    ) -> Result<Self, Invalid> {
        let env = Source(variables.into_iter().map(|(name, value)| (name.into(), value.into())).collect());
        let api_key = env.optional("SPEECH_API_KEY");
        if api_key.is_some_and(|key| key.len() < 24 || !key.bytes().all(|b| b.is_ascii_graphic())) {
            return invalid("SPEECH_API_KEY must contain at least 24 visible ASCII characters");
        }
        let host = env.text("SPEECH_HOST").unwrap_or("127.0.0.1").to_owned();
        if host.is_empty() {
            return invalid("SPEECH_HOST must not be empty");
        }
        let profile = env.choice(
            "SPEECH_PROFILE",
            Profile::Compact,
            &[("bilingual", Profile::Bilingual), ("vi-cpu", Profile::ViCpu), ("compact", Profile::Compact)],
        )?;
        let pronunciations = env.optional("SPEECH_PRONUNCIATIONS").map(PathBuf::from);
        if pronunciations.is_some() && profile != Profile::Compact {
            return invalid("SPEECH_PRONUNCIATIONS requires SPEECH_PROFILE=compact");
        }
        let backend = env.optional("SPEECH_ENGLISH_STT");
        let english = match backend {
            None => None,
            Some("whisper" | "ct2") => Some(true),
            Some("tinyasr") => Some(false),
            Some(_) => return invalid("SPEECH_ENGLISH_STT must be one of: tinyasr, whisper, ct2"),
        };
        if !matches!(env.optional("SPEECH_ZIPFORMER"), None | Some("0")) {
            return invalid("SPEECH_ZIPFORMER was removed. TinyASR hears Vietnamese. Unset it");
        }
        let cuda = env.choice("SPEECH_DEVICE", false, &[("cpu", false), ("cuda", true)])?;
        let ct2_dir = env.optional("SPEECH_CT2_DIR").map(PathBuf::from);
        if profile != Profile::Compact && english == Some(true) {
            return invalid("SPEECH_ENGLISH_STT=whisper or ct2 needs SPEECH_PROFILE=compact");
        }
        if backend == Some("ct2") && ct2_dir.is_none() {
            return invalid("SPEECH_ENGLISH_STT=ct2 requires SPEECH_CT2_DIR");
        }
        if profile != Profile::Bilingual && backend != Some("ct2") && (ct2_dir.is_some() || cuda) {
            return invalid(
                "SPEECH_CT2_DIR and SPEECH_DEVICE need SPEECH_PROFILE=bilingual or compact with SPEECH_ENGLISH_STT=ct2",
            );
        }
        if cuda && ct2_dir.is_none() {
            return invalid("SPEECH_DEVICE=cuda requires SPEECH_CT2_DIR");
        }
        let vieneu = match (env.optional("VIENEU_URL"), env.optional("VIENEU_API_KEY")) {
            (None, _) => None,
            (Some(_), None) => return invalid("VIENEU_API_KEY is required with VIENEU_URL"),
            // Texts and the key must not cross a network in the clear.
            (Some(url), Some(_)) if !private_address(url) => {
                return invalid("VIENEU_URL must use https outside this machine and its private network");
            }
            (Some(url), Some(key)) => Some((url.to_owned(), Secret::new(key))),
        };
        Ok(Self {
            api_key: api_key.map(Secret::new),
            host,
            port: env.number("SPEECH_PORT", 8766, 1..=65535)? as u16,
            drain_seconds: env.number("SPEECH_DRAIN_SECONDS", 60, 1..=600)?,
            rate_per_minute: env.number("SPEECH_RATE_PER_MINUTE", 120, 1..=100_000)? as u32,
            queue: env.number("SPEECH_QUEUE", 4, 0..=64)? as usize,
            queue_seconds: env.number("SPEECH_QUEUE_SECONDS", 10, 1..=60)?,
            profile,
            whisper_for_english: profile == Profile::Compact && english != Some(false),
            threads: env.number("SPEECH_THREADS", 2, 1..=32)? as usize,
            parallel: env.number("SPEECH_PARALLEL", 1, 1..=32)? as usize,
            cuda,
            models: env.text("SPEECH_MODELS").unwrap_or("models").into(),
            pronunciations,
            bundles: env.optional("SPEECH_BUNDLES").map(PathBuf::from),
            ct2_dir,
            vieneu,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "0123456789abcdef0123456789abcdef";

    fn load(variables: &[(&str, &str)]) -> Result<Settings, Invalid> {
        Settings::load(variables.iter().copied())
    }

    #[test]
    fn configuration_errors_name_the_variable_only() {
        for (name, value) in [
            ("SPEECH_API_KEY", "too-short-value"),
            ("SPEECH_API_KEY", "khóa-có-dấu-và-đủ-dài-để-thử"),
            ("SPEECH_API_KEY", "spaces are not allowed in here"),
            ("SPEECH_THREADS", "many-value"),
            ("SPEECH_THREADS", ""),
            ("SPEECH_PARALLEL", "0"),
            ("SPEECH_PORT", "70000"),
            ("SPEECH_PROFILE", "other-value"),
            ("SPEECH_ENGLISH_STT", "other-value"),
            ("SPEECH_QUEUE_SECONDS", "-1"),
            ("SPEECH_DEVICE", "unknown-device"),
            ("SPEECH_DRAIN_SECONDS", "601"),
            ("SPEECH_QUEUE", "65"),
            ("VIENEU_URL", "http://hidden-value"),
        ] {
            let message = load(&[(name, value)]).unwrap_err().to_string();
            assert!(message.contains(name), "{message}");
            assert!(value.is_empty() || !message.contains(value), "{message}");
        }
        for name in ["SPEECH_THREADS", "SPEECH_RATE_PER_MINUTE", "SPEECH_PORT"] {
            assert!(load(&[(name, "0")]).unwrap_err().0.contains(name));
        }
        assert!(load(&[("SPEECH_HOST", "")]).is_err());
        assert!(load(&[("SPEECH_PROFILE", "vi-cpu"), ("SPEECH_PRONUNCIATIONS", "dict")]).is_err());
        assert!(load(&[("SPEECH_PRONUNCIATIONS", "")]).unwrap().pronunciations.is_none());
    }

    #[test]
    fn compact_ct2_is_explicit_and_needs_weights() {
        let backend = ("SPEECH_ENGLISH_STT", "ct2");
        let weights = ("SPEECH_CT2_DIR", "weights");
        assert!(load(&[backend]).is_err());
        for profile in ["vi-cpu", "bilingual"] {
            assert!(load(&[backend, weights, ("SPEECH_PROFILE", profile)]).is_err());
        }
        let settings = load(&[backend, weights, ("SPEECH_DEVICE", "cuda")]).unwrap();
        assert!(settings.cuda && settings.whisper_for_english);
    }

    #[test]
    fn default_profile_rejects_options_of_other_profiles() {
        assert_eq!(load(&[]).unwrap().profile, Profile::Compact);
        for (name, value) in [("SPEECH_CT2_DIR", "weights"), ("SPEECH_DEVICE", "cuda")] {
            let message = load(&[(name, value)]).unwrap_err().0;
            assert!(message.contains("SPEECH_PROFILE=bilingual"), "{message}");
        }
        // An old environment with the model switched off still starts. One that wants it is told.
        assert!(load(&[("SPEECH_PROFILE", "vi-cpu"), ("SPEECH_ZIPFORMER", "0")]).is_ok());
        assert!(load(&[("SPEECH_ZIPFORMER", "1")]).unwrap_err().0.contains("TinyASR"));
        let gpu = [("SPEECH_PROFILE", "bilingual"), ("SPEECH_DEVICE", "cuda")];
        assert!(load(&gpu).unwrap_err().0.contains("SPEECH_CT2_DIR"));
    }

    #[test]
    fn the_voice_server_is_private_or_encrypted() {
        let open = |url| load(&[("VIENEU_URL", url), ("VIENEU_API_KEY", "hush")]);
        for url in [
            "https://voice.example.org",
            "http://127.0.0.1:8000",
            "http://[::1]:8000",
            "http://10.0.0.5:8000",
            "http://vieneu:8000",
            "http://localhost:8000/x",
        ] {
            assert!(open(url).is_ok(), "{url}");
        }
        for url in [
            "http://voice.example.org",
            "http://8.8.8.8:8000",
            "http://[2001:db8::1]:80",
            "http://localhost@voice.example.org",
            "http://",
            "ftp://vieneu",
            "vieneu:8000",
        ] {
            let message = open(url).unwrap_err().0;
            assert!(message.contains("https") && !message.contains(url), "{message}");
        }
    }

    #[test]
    fn only_the_compact_profile_can_add_whisper() {
        let whisper = |variables: &[(&str, &str)]| load(variables).unwrap().whisper_for_english;
        assert!(whisper(&[]));
        // Compose passes an empty value when the variable is unset.
        assert!(whisper(&[("SPEECH_ENGLISH_STT", "")]));
        assert!(!whisper(&[("SPEECH_ENGLISH_STT", "tinyasr")]));
        assert!(!whisper(&[("SPEECH_PROFILE", "bilingual")]));
        let both = [("SPEECH_ENGLISH_STT", "whisper"), ("SPEECH_PROFILE", "bilingual")];
        assert!(load(&both).unwrap_err().0.contains("SPEECH_PROFILE=compact"));
    }

    #[test]
    fn safe_defaults_and_secrets_hidden() {
        let settings = load(&[("SPEECH_API_KEY", KEY), ("VIENEU_URL", ""), ("VIENEU_API_KEY", "")]).unwrap();
        assert_eq!((settings.host.as_str(), settings.port), ("127.0.0.1", 8766));
        assert!(Settings::load([("SPEECH_PORT", "1")]).unwrap().serving_key().is_err());
        let names = [Profile::Compact, Profile::Bilingual, Profile::ViCpu].map(Profile::name);
        assert_eq!(names, ["compact", "bilingual", "vi-cpu"]);
        assert!(settings.vieneu.is_none() && !settings.cuda);
        assert!(!format!("{settings:?}").contains(KEY));
        assert_eq!(settings.api_key.unwrap().expose(), KEY);
        let named = load(&[("VIENEU_URL", "http://voice"), ("VIENEU_API_KEY", "hush")]).unwrap();
        assert!(!format!("{named:?}").contains("hush"));
    }
}
