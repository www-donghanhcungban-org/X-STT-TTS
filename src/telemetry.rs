//! JSON logs and W3C trace context. Never records request text, audio or credentials.

use std::cell::RefCell;
use std::io::Write;
use std::sync::{Mutex, OnceLock, PoisonError};

use serde_json::{Map, Value, json};

/// Identifiers of one request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trace {
    pub request_id: String,
    pub trace_id: String,
    flags: String,
}

fn random_hex(bytes: usize) -> String {
    let mut data = vec![0; bytes];
    getrandom::fill(&mut data).expect("the operating system provides random numbers");
    data.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn is_lower_hex(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

impl Trace {
    /// Keep well-formed identifiers from the caller. Replace anything else.
    pub fn begin(request_id: &str, traceparent: &str) -> Self {
        let parts: Vec<&str> = traceparent.split('-').collect();
        let (trace_id, flags) = match parts[..] {
            ["00", trace, span, flags]
                if is_lower_hex(trace, 32)
                    && is_lower_hex(span, 16)
                    && is_lower_hex(flags, 2)
                    && trace.bytes().any(|b| b != b'0')
                    && span.bytes().any(|b| b != b'0') =>
            {
                (trace.to_owned(), flags.to_owned())
            }
            _ => (random_hex(16), "01".to_owned()),
        };
        let plain = |b: u8| b.is_ascii_alphanumeric() || b"._-".contains(&b);
        let keep = (1..=64).contains(&request_id.len()) && request_id.bytes().all(plain);
        let request_id = if keep { request_id.to_owned() } else { random_hex(16) };
        Self { request_id, trace_id, flags }
    }

    /// Header for a call made on behalf of this request.
    pub fn traceparent(&self) -> String {
        format!("00-{}-{}-{}", self.trace_id, random_hex(8), self.flags)
    }

    /// Run blocking work with this trace as the current one of its thread.
    pub fn scope<T>(self, work: impl FnOnce() -> T) -> T {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                CURRENT.set(None);
            }
        }
        CURRENT.set(Some(self));
        let _reset = Reset;
        work()
    }

    /// The trace of the request that this thread works for.
    pub fn current() -> Option<Self> {
        CURRENT.with_borrow(Clone::clone)
    }
}

thread_local! {
    static CURRENT: RefCell<Option<Trace>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warning,
    Error,
}

impl Level {
    fn name(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warning => "WARNING",
            Self::Error => "ERROR",
        }
    }
}

/// One log line. JSON escapes line breaks and control characters from callers.
pub fn line(level: Level, message: &str, trace: Option<&Trace>, fields: &Value) -> String {
    let mut entry = Map::new();
    entry.insert("time".into(), format!("{:.3}", jiff::Timestamp::now()).into());
    entry.insert("level".into(), level.name().into());
    entry.insert("message".into(), message.into());
    if let Some(trace) = trace {
        entry.insert("request_id".into(), trace.request_id.as_str().into());
        entry.insert("trace_id".into(), trace.trace_id.as_str().into());
    }
    entry.extend(fields.as_object().cloned().into_iter().flatten());
    Value::Object(entry).to_string()
}

/// Tests read the lines here instead of standard error.
pub static CAPTURE: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

pub fn log(level: Level, message: &str, trace: Option<&Trace>, fields: Value) {
    let text = line(level, message, trace, &fields);
    if let Some(lines) = CAPTURE.get() {
        lines.lock().unwrap_or_else(PoisonError::into_inner).push(text);
        return;
    }
    // A closed log pipe must not stop the service.
    let _ = writeln!(std::io::stderr().lock(), "{text}");
}

/// Log where a panic happened, not its message: libraries may quote their input.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let place = info.location().map(|at| format!("{}:{}", at.file(), at.line()));
        let trace = Trace::current();
        let fields = json!({"exception.type": "panic", "exception.location": place});
        log(Level::Error, "unhandled error", trace.as_ref(), fields);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_identifiers() {
        let parent = format!("00-{}-{}-01", "a".repeat(32), "b".repeat(16));
        let trace = Trace::begin("studio-7", &parent);
        assert_eq!((trace.request_id.as_str(), trace.trace_id), ("studio-7", "a".repeat(32)));
        let zeros = format!("00-{}-{}-01", "0".repeat(32), "b".repeat(16));
        for junk in ["junk", "", &parent.to_uppercase(), &zeros, &format!("{parent}-x")] {
            let trace = Trace::begin("bad id\t!", junk);
            assert!(is_lower_hex(&trace.trace_id, 32) && trace.trace_id != "a".repeat(32));
            assert!(is_lower_hex(&trace.request_id, 32));
        }
        assert_ne!(Trace::begin(&"x".repeat(65), "").request_id.len(), 65);
    }

    #[test]
    fn outgoing_trace_has_a_new_span() {
        let parent = format!("00-{}-{}-00", "a".repeat(32), "b".repeat(16));
        let header = Trace::begin("", &parent).traceparent();
        let parts: Vec<_> = header.split('-').collect();
        assert_eq!((parts[0], parts[1], parts[3]), ("00", "a".repeat(32).as_str(), "00"));
        assert!(is_lower_hex(parts[2], 16) && parts[2] != "b".repeat(16));
    }

    #[test]
    fn scope_ends_with_the_work() {
        let trace = Trace::begin("one", "");
        assert_eq!(trace.clone().scope(Trace::current), Some(trace.clone()));
        let _ = std::panic::catch_unwind(|| trace.scope(|| std::panic::resume_unwind(Box::new(1))));
        assert_eq!(Trace::current(), None);
    }

    #[test]
    fn log_lines_cannot_be_forged() {
        let text = line(Level::Warning, "a\n[ERROR] fake", None, &json!({"route": "/\r\n{}"}));
        assert!(!text.contains(['\n', '\r']));
        let entry: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((&entry["message"], &entry["level"]), (&json!("a\n[ERROR] fake"), &json!("WARNING")));
    }
}
