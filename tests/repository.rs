//! Checks on the repository itself, so that documents and settings cannot drift from the code.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn read(name: &str) -> String {
    std::fs::read_to_string(root().join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// Tracked files of this project, without the archive and the vendored framework.
fn tracked() -> Vec<PathBuf> {
    let git = Command::new("git").args(["ls-files", "-z"]).current_dir(root()).output().unwrap();
    assert!(git.status.success(), "needs a git checkout");
    let names = String::from_utf8(git.stdout).unwrap();
    let ours = |name: &&str| {
        !name.is_empty() && !["archive/", ".xtemplates/", ".claude/"].iter().any(|dir| name.starts_with(dir))
    };
    let files: Vec<_> = names
        .split('\0')
        .filter(ours)
        .map(PathBuf::from)
        .filter(|name| root().join(name).is_file())
        .collect();
    assert!(files.len() > 50);
    files
}

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension().is_some_and(|found| extensions.iter().any(|extension| found == *extension))
}

#[test]
fn text_files_are_utf8() {
    let text = ["rs", "md", "json", "yaml", "yml", "toml", "sh", "mjs", "lock"];
    for name in tracked().iter().filter(|name| has_extension(name, &text)) {
        let data = std::fs::read(root().join(name)).unwrap();
        assert!(!data.starts_with(b"\xef\xbb\xbf"), "{} starts with a BOM", name.display());
        assert!(std::str::from_utf8(&data).is_ok(), "{} is not UTF-8", name.display());
    }
}

#[test]
fn the_readme_has_every_section() {
    let readme = read("README.md");
    for heading in ["Cài trên", "Chạy trực tiếp", "Biến môi trường", "Kiểm thử", "Đóng góp", "Giấy phép"]
    {
        assert!(readme.contains(&format!("\n## {heading}")), "README.md has no section {heading}");
    }
}

/// Quoted names in the settings module are the variables that the service reads.
#[test]
fn the_readme_explains_every_variable() {
    let (source, readme) = (read("src/config.rs"), read("README.md"));
    let code = source.split("#[cfg(test)]").next().unwrap();
    let names: std::collections::BTreeSet<&str> = code
        .split('"')
        .filter(|text| text.starts_with("SPEECH_") || text.starts_with("VIENEU_"))
        .filter(|text| text.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'))
        .collect();
    assert!(names.len() > 15, "{names:?}");
    for name in names {
        // Removed. The code only refuses it.
        if name != "SPEECH_ZIPFORMER" {
            assert!(readme.contains(&format!("`{name}`")), "README.md does not explain {name}");
        }
    }
}

#[test]
fn links_between_documents_work() {
    let mut checked = 0;
    for name in tracked().iter().filter(|name| has_extension(name, &["md"])) {
        // The framework's own documents and issue forms.
        if ["docs/framework", ".github", "docs/xtemplates-feedback"].iter().any(|dir| name.starts_with(dir)) {
            continue;
        }
        let text = std::fs::read_to_string(root().join(name)).unwrap();
        for target in text.split("](").skip(1).filter_map(|rest| rest.split(')').next()) {
            let file = target.split('#').next().unwrap();
            if file.is_empty() || file.contains("://") || file.starts_with("mailto:") || file.contains(' ') {
                continue;
            }
            let folder = root().join(name).parent().unwrap().to_owned();
            assert!(folder.join(file).exists(), "{} links to {target}", name.display());
            checked += 1;
        }
    }
    assert!(checked > 20, "{checked}");
}

#[test]
fn certificates_are_always_checked() {
    let switches = ["disable_verification", "danger_accept", "NODE_TLS_REJECT", "--insecure", "curl -k"];
    for name in tracked().iter().filter(|name| has_extension(name, &["rs", "sh", "mjs", "yaml", "yml"])) {
        if name == Path::new("tests/repository.rs") {
            continue;
        }
        let text = std::fs::read_to_string(root().join(name)).unwrap();
        for switch in switches {
            assert!(!text.contains(switch), "{} has {switch}", name.display());
        }
    }
}

#[test]
fn gate_changes_need_a_current_owner_review() {
    let owners = read(".github/CODEOWNERS");
    for path in ["/.github/", "/archive/xgold/", "/.claude/settings*.json", "/.husky/", "/scripts/"] {
        let line = owners.lines().find(|line| line.split_whitespace().next() == Some(path));
        assert!(line.is_some_and(|line| line.split_whitespace().skip(1).count() >= 2), "{path}");
    }
    let policy: serde_json::Value = serde_json::from_str(&read(".github/rulesets/main.json")).unwrap();
    let review = policy["rules"].as_array().unwrap().iter().find(|r| r["type"] == "pull_request").unwrap();
    for field in ["require_code_owner_review", "dismiss_stale_reviews_on_push"] {
        assert_eq!(review["parameters"][field], true, "{field}");
    }
}

#[test]
fn ffmpeg_download_retries_connection_resets_and_checks_the_archive() {
    let script = read("scripts/build-ffmpeg.sh");
    let download = script.split_once("curl ").unwrap().1.split_once("mv ").unwrap().0;
    // curl's default retry list excludes handshake resets (exit 35).
    assert!(download.contains("--retry 3 ") && download.contains("--retry-all-errors"));
    assert!(download.contains("--connect-timeout ") && download.contains("--max-time "));
    assert!(download.contains("--output \"$name.part\""));
    let (before_extract, _) = script.split_once("tar --extract").unwrap();
    assert!(before_extract.contains("echo \"$digest  $name\" | sha256sum --check"));
}
