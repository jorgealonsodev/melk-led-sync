//! Native Linux launcher for melk-led-sync.
//!
//! Without arguments it opens the live manual-control window. With
//! `--background` it serves the engine over the private local IPC channel.

#![forbid(unsafe_code)]

use std::process::ExitCode;

use melk_led_sync_ui::Language;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => {
            let language = locale_language();
            match melk_led_sync_ui::live::run(language) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("melk-led-sync-app: could not open the window: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        [arg] if arg == "--background" => match melk_led_sync_engine::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("melk-led-sync-app: {error}");
                ExitCode::FAILURE
            }
        },
        [arg] if arg == "--help" || arg == "-h" => {
            println!(
                "melk-led-sync-app [--background]\n\n  (no arguments)  open the live control window\n  --background    run the local engine in the foreground until it receives Quit"
            );
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: melk-led-sync-app [--background]");
            ExitCode::from(2)
        }
    }
}

fn locale_language() -> Language {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|key| std::env::var(key).ok())
        .unwrap_or_default();
    Language::from_locale(&locale)
}
