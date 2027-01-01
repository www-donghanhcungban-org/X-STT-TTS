use std::collections::BTreeSet;
use xspeech::config::{Profile, Settings};

#[test]
fn server_example_covers_the_schema_and_contains_no_credentials() {
    let source = include_str!("../src/config.rs").split("#[cfg(test)]").next().unwrap();
    let expected: BTreeSet<_> = source
        .split('"')
        .skip(1)
        .step_by(2)
        .filter(|s| s.starts_with("SPEECH_") || s.starts_with("VIENEU_"))
        .filter(|s| s.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'))
        .collect();
    let mut keys = BTreeSet::new();
    let mut pairs = Vec::new();
    for line in include_str!("../.env.example").lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, value) = line.split_once('=').unwrap();
        assert!(keys.insert(name), "duplicate variable {name}");
        if name.ends_with("_API_KEY") {
            assert!(value.is_empty(), "credential in example");
        }
        pairs.push((name, value));
    }
    assert_eq!(keys, expected);
    let settings = Settings::load(pairs).unwrap();
    assert_eq!(settings.profile, Profile::Compact);
    assert_eq!(settings.host, "127.0.0.1");
    assert!(settings.serving_key().is_err());
}
