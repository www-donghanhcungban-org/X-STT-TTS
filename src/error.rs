//! What can go wrong while serving one request.

use std::fmt;

/// Variants carry fixed texts only. Request text, audio and credentials cannot reach a log through them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidAudio,
    TooLong,
    /// The separate VieNeu server did not answer properly.
    Upstream(&'static str),
    /// The model's queue is full or the wait took too long.
    Busy,
    Failed(&'static str),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Stable name for log searches.
    pub fn kind(self) -> &'static str {
        match self {
            Self::InvalidAudio => "InvalidAudio",
            Self::TooLong => "TooLong",
            Self::Upstream(_) => "Upstream",
            Self::Busy => "Busy",
            Self::Failed(_) => "Failed",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidAudio => "invalid audio",
            Self::TooLong => "audio too long",
            Self::Busy => "engine busy",
            Self::Upstream(text) | Self::Failed(text) => text,
        })
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_has_a_name_and_a_text() {
        for (error, kind, text) in [
            (Error::InvalidAudio, "InvalidAudio", "invalid audio"),
            (Error::TooLong, "TooLong", "audio too long"),
            (Error::Upstream("a"), "Upstream", "a"),
            (Error::Busy, "Busy", "engine busy"),
            (Error::Failed("b"), "Failed", "b"),
        ] {
            assert_eq!((error.kind(), error.to_string().as_str()), (kind, text));
        }
    }
}
