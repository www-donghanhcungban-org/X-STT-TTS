//! The program as a process: exit codes, logs and a clean stop.

use std::io::{BufRead, BufReader, Read};
use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

const KEY: &str = "0123456789abcdef0123456789abcdef";

fn clean(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("SPEECH_") || name.to_string_lossy().starts_with("VIENEU_") {
            command.env_remove(name);
        }
    }
    command
}

fn xspeech(arguments: &[&str], variables: &[(&str, &str)]) -> (i32, String, String) {
    let mut command = clean(env!("CARGO_BIN_EXE_xspeech"));
    let output = command.args(arguments).envs(variables.iter().copied()).output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (output.status.code().unwrap(), text(output.stdout), text(output.stderr))
}

#[test]
fn a_bad_environment_stops_the_start() {
    for (variables, name) in [
        (&[][..], "SPEECH_API_KEY"),
        (&[("SPEECH_API_KEY", "short")][..], "SPEECH_API_KEY"),
        (&[("SPEECH_API_KEY", KEY), ("SPEECH_THREADS", "x")][..], "SPEECH_THREADS"),
    ] {
        let (code, _, errors) = xspeech(&[], variables);
        assert_eq!(code, 2);
        assert!(errors.contains(name) && errors.lines().count() == 1 && !errors.contains(KEY), "{errors}");
    }
}

#[test]
fn missing_weights_stop_the_start() {
    let empty = tempfile::tempdir().unwrap();
    let models = empty.path().to_str().unwrap();
    let (code, _, errors) = xspeech(&["serve"], &[("SPEECH_API_KEY", KEY), ("SPEECH_MODELS", models)]);
    assert_eq!(code, 1);
    let last: Value = serde_json::from_str(errors.lines().last().unwrap()).unwrap();
    assert_eq!(last["level"], "ERROR");
    assert!(last["error"].as_str().unwrap().contains("xspeech models"));
}

#[test]
fn commands_explain_themselves() {
    let (code, output, _) = xspeech(&["--help"], &[]);
    assert!(code == 0 && output.contains("healthcheck"));
    // Secrets come from the environment only: an argument would show in the process list.
    for wrong in [
        &["other"][..],
        &["serve", "--key", KEY],
        &["--api-key", KEY],
        &["benchmark"],
        &["benchmark", "a.csv", "fr", "tinyasr"],
    ] {
        let (code, _, errors) = xspeech(wrong, &[]);
        assert!(code == 2 && errors.contains("Usage") && !errors.contains(KEY), "{wrong:?}");
    }
    // Nothing listens on this port.
    let (code, _, errors) = xspeech(&["healthcheck"], &[("SPEECH_PORT", &free_port().to_string())]);
    assert!(code == 1 && !errors.is_empty());
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

struct Server {
    process: Child,
    port: u16,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

impl Server {
    fn start(drain: &str) -> Self {
        Self::with(&[("SPEECH_DRAIN_SECONDS", drain)])
    }

    fn with(variables: &[(&str, &str)]) -> Self {
        let port = free_port();
        let mut command = clean(env!("CARGO_BIN_EXE_fake_server"));
        command.env("SPEECH_API_KEY", KEY).env("SPEECH_PORT", port.to_string());
        command.envs(variables.iter().copied());
        let process = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let server = Self { process, port };
        let port = port.to_string();
        for _ in 0..200 {
            if xspeech(&["healthcheck"], &[("SPEECH_PORT", &port)]).0 == 0 {
                return server;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("the server did not start");
    }

    fn command(&self, arguments: &[&str], extra: &[(&str, &str)]) -> (i32, String, String) {
        let port = self.port.to_string();
        let all = [("SPEECH_API_KEY", KEY), ("SPEECH_PORT", port.as_str())];
        let variables: Vec<_> = all.into_iter().chain(extra.iter().copied()).collect();
        xspeech(arguments, &variables)
    }

    fn speak(&self, text: &str) -> std::thread::JoinHandle<Option<(u16, String)>> {
        let url = format!("http://127.0.0.1:{}/v1/audio/speech", self.port);
        let body = serde_json::json!({"voice": "dl-bich-tinh", "input": text});
        std::thread::spawn(move || {
            let agent: ureq::Agent =
                ureq::Agent::config_builder().http_status_as_error(false).proxy(None).build().into();
            let sent = agent.post(url).header("Authorization", format!("Bearer {KEY}")).send_json(body);
            let mut response = sent.ok()?;
            Some((response.status().as_u16(), response.body_mut().read_to_string().ok()?))
        })
    }

    fn wait_for_speech(&mut self) {
        let mut line = String::new();
        BufReader::new(self.process.stdout.as_mut().unwrap()).read_line(&mut line).unwrap();
        assert_eq!(line, "speaking\n");
    }

    fn terminate(&mut self) -> (Option<i32>, Vec<Value>, Duration) {
        let started = Instant::now();
        assert!(Command::new("kill").arg(self.process.id().to_string()).status().unwrap().success());
        let mut logs = String::new();
        self.process.stderr.as_mut().unwrap().read_to_string(&mut logs).unwrap();
        let code = self.process.wait().unwrap().code();
        assert!(!logs.contains(KEY));
        (code, logs.lines().map(|line| serde_json::from_str(line).unwrap()).collect(), started.elapsed())
    }
}

#[test]
fn sigterm_finishes_the_running_request() {
    let mut server = Server::start("30");
    let caller = server.speak("sleep 1000");
    server.wait_for_speech();
    let (code, logs, _) = server.terminate();
    assert_eq!(code, Some(0));
    assert_eq!(caller.join().unwrap(), Some((200, "done".into())));
    assert_eq!(logs.last().unwrap()["status"], 200);
}

#[test]
fn the_drain_period_is_a_limit() {
    let mut server = Server::start("1");
    let caller = server.speak("sleep 20000");
    server.wait_for_speech();
    let (code, _, elapsed) = server.terminate();
    assert_eq!(code, Some(0));
    assert!(elapsed < Duration::from_secs(10), "{elapsed:?}");
    assert_eq!(caller.join().unwrap(), None);
}

#[test]
fn a_panic_reaches_neither_the_caller_nor_the_log() {
    let mut server = Server::start("5");
    let (status, body) = server.speak("panic").join().unwrap().unwrap();
    assert!(status == 500 && body.contains("internal_error") && !body.contains("private"));
    let (_, logs, _) = server.terminate();
    assert!(!format!("{logs:?}").contains("private"));
    assert!(logs.iter().any(|line| line["exception.type"] == "panic"));
}

#[test]
fn smoke_checks_a_running_server() {
    let bilingual = [("SPEECH_PROFILE", "bilingual")];
    let vietnamese = [("SPEECH_PROFILE", "vi-cpu")];
    for (variables, lines) in [(&[][..], 2), (&bilingual, 2), (&vietnamese, 1)] {
        let server = Server::with(variables);
        let folder = tempfile::tempdir().unwrap();
        let output = folder.path().join("samples");
        let (code, report, errors) =
            server.command(&["smoke"], &[("SMOKE_OUTPUT", output.to_str().unwrap())]);
        assert_eq!((code, report.lines().count()), (0, lines), "{errors}");
        assert_eq!(std::fs::read_dir(output).unwrap().count(), lines);
        for line in report.lines() {
            assert_eq!(serde_json::from_str::<Value>(line).unwrap()["word_errors"], 0);
        }
    }
    let server = Server::with(&[("FAKE_TRANSCRIPT", "something else")]);
    let url = format!("http://127.0.0.1:{}/", server.port);
    let (code, _, errors) = xspeech(&["smoke"], &[("SPEECH_API_KEY", KEY), ("SPEECH_URL", &url)]);
    assert!(code == 1 && errors.contains("Unexpected transcript"));
}

#[test]
fn smoke_refuses_incomplete_voice_catalogs() {
    for (profile, omitted) in [
        ("vi-cpu", "vi-vais"),
        ("bilingual", "af_heart"),
        ("compact", "dl-bich-tinh"),
        ("compact", "dl-nora-grant"),
    ] {
        let server = Server::with(&[("SPEECH_PROFILE", profile), ("FAKE_OMIT_VOICE", omitted)]);
        let (code, output, errors) = server.command(&["smoke"], &[]);
        assert_eq!(code, 1, "{profile} missing {omitted}");
        assert!(output.is_empty() && errors.contains("Incomplete voice catalog"), "{errors}");
    }
}

#[test]
fn smoke_propagates_rate_limits_instead_of_skipping_probes() {
    // Refuse the model list for vi-cpu, speech for compact, then transcription for compact.
    for (profile, limit) in [("vi-cpu", "1"), ("compact", "1"), ("compact", "2")] {
        let server = Server::with(&[("SPEECH_PROFILE", profile), ("SPEECH_RATE_PER_MINUTE", limit)]);
        let (code, output, errors) = server.command(&["smoke"], &[]);
        assert_eq!(code, 1);
        assert!(output.is_empty() && errors.contains("429"), "{profile}/{limit}: {errors}");
    }
}

#[test]
fn benchmark_scores_labeled_recordings() {
    let server = Server::with(&[("FAKE_TRANSCRIPT", "Xin chào")]);
    let folder = tempfile::tempdir().unwrap();
    let manifest = folder.path().join("labels.csv");
    std::fs::write(folder.path().join("a.wav"), b"a").unwrap();
    let rows = "file,language,reference\na.wav,vi,Xin chào bạn\na.wav,vi,\nmissing.wav,en,Hello\na.wav,en,\n";
    std::fs::write(&manifest, rows).unwrap();
    let path = manifest.to_str().unwrap();
    let (code, report, errors) = server.command(&["benchmark", path, "vi", "tinyasr", "whisper-1"], &[]);
    assert_eq!((code, report.lines().count()), (0, 2), "{errors}");
    let first: Value = serde_json::from_str(report.lines().next().unwrap()).unwrap();
    assert_eq!((&first["wer"], &first["labeled"]), (&0.3333.into(), &1.into()));
    assert_eq!((&first["n"], &first["audio_s"]), (&2.into(), &2.0.into()));
    assert_eq!(server.command(&["benchmark", path, "en", "tinyasr"], &[]).0, 1, "a recording is missing");
}

#[test]
fn a_taken_port_stops_the_start() {
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    let mut command = clean(env!("CARGO_BIN_EXE_fake_server"));
    let output = command.env("SPEECH_API_KEY", KEY).env("SPEECH_PORT", port).output().unwrap();
    assert!(!output.status.success());
}

#[test]
fn the_installer_uses_local_bundles_first() {
    let (models, bundles) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let folders = [
        ("SPEECH_MODELS", models.path().to_str().unwrap()),
        ("SPEECH_BUNDLES", bundles.path().to_str().unwrap()),
    ];
    let (code, _, errors) = xspeech(&["models"], &folders);
    assert!(code == 1 && errors.starts_with("Cannot install sherpa-onnx-whisper-turbo.tar.bz2"), "{errors}");
    assert_eq!(xspeech(&["models"], &[("SPEECH_PORT", "x")]).0, 1);
}

#[test]
fn tools_refuse_invalid_settings_before_contacting_a_server() {
    for args in [
        &["healthcheck"][..],
        &["voices"],
        &["smoke"],
        &["benchmark", "missing.csv", "vi", "tinyasr"],
        &["profile", "missing.csv", "vi", "tinyasr"],
    ] {
        let (code, output, errors) = xspeech(args, &[("SPEECH_PORT", "invalid")]);
        assert_eq!(code, 1, "{args:?}");
        assert!(output.is_empty() && errors.contains("SPEECH_PORT"), "{args:?}: {errors}");
    }
}

#[test]
fn profile_checks_references_before_loading_models() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = dir.path().join("labels.csv");
    let path = manifest.to_str().unwrap();
    let env = [("SPEECH_MODELS", dir.path().to_str().unwrap())];
    let profile = || xspeech(&["profile", path, "vi", "tinyasr"], &env);
    assert_eq!(profile().0, 1);
    for command in ["benchmark", "profile"] {
        std::fs::write(&manifest, "file,language,reference\na.wav,vi\n").unwrap();
        let (code, output, errors) = xspeech(&[command, path, "vi", "tinyasr"], &env);
        assert_eq!(code, 1);
        assert!(output.is_empty() && errors.contains("CSV"), "{errors}");
    }
    std::fs::write(&manifest, "file,language,reference\na.wav,vi,\n").unwrap();
    assert!(profile().2.contains("Supply at least one reference"));
    std::fs::write(&manifest, "file,language,reference\na.wav,vi,Xin chào\n").unwrap();
    assert!(profile().2.contains("xspeech models"));
    assert_eq!(xspeech(&["voices"], &env).0, 1);
}

#[test]
fn smoke_refuses_unusable_output_paths() {
    let server = Server::start("5");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("occupied");
    std::fs::write(&file, b"keep").unwrap();
    std::fs::create_dir(dir.path().join("vi.mp3")).unwrap();
    for path in [file.as_path(), dir.path()] {
        let (code, output, errors) = server.command(&["smoke"], &[("SMOKE_OUTPUT", path.to_str().unwrap())]);
        assert_eq!(code, 1);
        assert!(output.is_empty() && !errors.is_empty());
    }
    assert_eq!(std::fs::read(file).unwrap(), b"keep");
}
