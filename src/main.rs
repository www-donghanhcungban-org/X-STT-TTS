//! Validate the environment, then serve until SIGTERM and drain running requests.

use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use serde_json::json;
use xspeech::config::Settings;
use xspeech::engine::Engine;
use xspeech::telemetry::{self, Level};
use xspeech::{api, models, serve, tools};

const USAGE: &str = "\
Usage: xspeech [command]

  serve                                      Run the server (default)
  models                                     Download and verify the weights of the profile
  voices                                     List the DongLao voices
  healthcheck                                Ask the local server whether it is ready
  smoke                                      Speak and hear two sentences on a running server
  benchmark <csv> <vi|en> <model>...         Word errors and speed through the local server
  profile <csv> <vi|en> <model> [repeats]    Memory and speed inside one process

Settings come from environment variables, see README.md.";

fn run_server() -> ExitCode {
    telemetry::install_panic_hook();
    let checked = Settings::from_env().and_then(|settings| {
        let key = settings.serving_key()?.clone();
        Ok((settings, key))
    });
    let (settings, key) = match checked {
        Ok(checked) => checked,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let fields = json!({"profile": settings.profile.name(), "threads": settings.threads});
    telemetry::log(Level::Info, "starting", None, fields);
    let served = Engine::open(&settings)
        .map_err(|error| ("cannot load the models", telemetry::exception("Load", &error)))
        .map(|engine| api::router(Arc::new(engine), &settings, &key))
        .and_then(|router| {
            serve::run(router, &settings)
                .map_err(|error| ("cannot serve", telemetry::exception("Serve", &error)))
        });
    if let Err((message, mut fields)) = served {
        fields["error"] = fields["exception.message"].clone();
        fields["exception.stacktrace"] = telemetry::stack().into();
        telemetry::log(Level::Error, message, None, fields);
        return ExitCode::FAILURE;
    }
    // A call that outlived the drain period may still run. Do not wait for it.
    std::process::exit(0)
}

fn main() -> ExitCode {
    let arguments: Vec<String> =
        std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let outcome = match words[..] {
        [] | ["serve"] => return run_server(),
        ["models"] => Settings::from_env()
            .map_err(Into::into)
            .and_then(|settings| models::install(&settings).map_err(Into::into)),
        ["voices"] => tools::voices(),
        ["healthcheck"] => tools::healthcheck(),
        ["smoke"] => tools::smoke(),
        ["benchmark", manifest, language @ ("vi" | "en"), _, ..] => {
            tools::benchmark(Path::new(manifest), language, &arguments[3..])
        }
        ["profile", manifest, language @ ("vi" | "en"), model] => {
            tools::profile(Path::new(manifest), model, language, 3)
        }
        ["profile", manifest, language @ ("vi" | "en"), model, repeats] => {
            // Zero is refused with a clear message.
            tools::profile(Path::new(manifest), model, language, repeats.parse().unwrap_or(0))
        }
        ["help" | "--help" | "-h"] => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
